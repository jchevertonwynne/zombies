#!/usr/bin/env python3
"""Put the dev's own announcer recordings through a radio filter and into the game, released as CC0.

    python3 tools/audio/announcer.py ~/takes                       # every line with a take in ~/takes
    python3 tools/audio/announcer.py ~/takes max_ammo nuke         # just these lines
    python3 tools/audio/announcer.py ~/takes --render-only --keep /tmp/radio   # just listen
    python3 tools/audio/announcer.py --list

The announcer's eight lines (#345) are recorded by the dev, one take per line, in a folder of files
named after the line: `max_ammo.wav`, `insta_kill.wav`, `double_points.wav`, `nuke.wav`,
`carpenter.wav`, `fire_sale.wav`, `hellhound_round.wav` and `sapper_warning.wav` (any format ffmpeg
reads; `--list` prints what each line says today). A line with no take is skipped and keeps the
espeak-ng line `tools/gen-sounds` made, which stays the fallback: delete a recorded file and run
`gen-sounds` to get it back.

Each take goes through the same chain, with ffmpeg:

1. To mono at 44.1 kHz, and the silence before and after the words cut away (below -45 dBFS), so a
   take needs no hand trimming.
2. The radio: a steep telephone band (300 Hz to 3.4 kHz), a nasal presence bump, hard compression
   and a soft clip, the short slap of a megaphone's horn, and a quiet bed of band-limited hiss.
3. The Sapper's warning gets the low bellow under it that its espeak line has (`bellow` in
   `tools/gen-sounds`), mixed after the radio so the band doesn't take it out; `--no-bed` drops it.
4. `process.py`: loudness to the `ui` group (-20 LUFS, where the espeak lines sit), mono, OGG q4,
   written over the line's plain file in `assets/audio/announcer/`, and a manifest entry stating our
   own CC0 release with this script as its source.

Every Player hears the same file: an Announcer cue is Flat and played on each machine by the same
events in Co-op as in single player, and a Co-op client loads its own copy of `assets/audio`.

Needs Python 3.9+ and `ffmpeg` with libvorbis. No third-party Python packages.
"""
import argparse
import array
import math
import pathlib
import random
import shutil
import subprocess
import sys
import tempfile
import wave

SR = 44100
HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
LICENCE = "CC0 (recorded for this project)"
SOURCE = "tools/audio/announcer.py"

# The take's file stem -> (slot under assets/audio, what the espeak line says today).
LINES = {
    "max_ammo": ("announcer/announcer_max_ammo", "Max Ammo!"),
    "insta_kill": ("announcer/announcer_insta_kill", "Insta-Kill!"),
    "double_points": ("announcer/announcer_double_points", "Double Points!"),
    "nuke": ("announcer/announcer_nuke", "Kaboom!"),
    "carpenter": ("announcer/announcer_carpenter", "Carpenter!"),
    "fire_sale": ("announcer/announcer_fire_sale", "Fire Sale!"),
    "hellhound_round": ("announcer/announcer_hellhound_round", "Fetch me their souls!"),
    "sapper_warning": ("announcer/sapper_warning", "Sapper inbound!"),
}
# Lines with the bellow under them.
BEDDED = {"sapper_warning"}
AUDIO_EXTENSIONS = (".wav", ".flac", ".aif", ".aiff", ".ogg", ".mp3", ".m4a")

TRIM = (
    "silenceremove=start_periods=1:start_threshold=-45dB:start_silence=0.04,"
    "areverse,silenceremove=start_periods=1:start_threshold=-45dB:start_silence=0.08,areverse,"
)
RADIO = (
    "highpass=f=300,highpass=f=300,lowpass=f=3400,lowpass=f=3400,"
    "equalizer=f=1800:t=q:w=1.0:g=6,equalizer=f=900:t=q:w=2.0:g=-3,"
    "acompressor=threshold=0.08:ratio=8:attack=2:release=90:makeup=6,"
    "asoftclip=type=tanh,"
    # The horn: two short, quiet reflections.
    "aecho=0.85:0.6:13|27:0.22|0.10,"
    "apad=pad_dur=0.08"
)
HISS = "anoisesrc=color=pink:amplitude=0.006:sample_rate=44100:seed=345,highpass=f=400,lowpass=f=3000"


def find_take(folder, line):
    for ext in AUDIO_EXTENSIONS:
        path = folder / f"{line}{ext}"
        if path.exists():
            return path
    return None


def bellow():
    """A low growl swelling in and dying away, as `bellow` in tools/gen-sounds (2.2 s, mono)."""
    rng = random.Random(0x0BADF00D)
    secs = 2.2
    out = array.array("f")
    for i in range(int(secs * SR)):
        t = i / SR
        swell = min(t / 0.6, 1.0) * math.exp(-max(t - 0.6, 0.0) * 1.4)
        freq = 70.0 - 20.0 * t / secs
        growl = math.sin(2 * math.pi * freq * t) + 0.5 * math.sin(2 * math.pi * freq * 2.0 * t)
        rasp = 1.0 + 0.4 * rng.uniform(-1.0, 1.0)
        out.append(growl * rasp * swell * 0.25)
    return out


def write_wav(path, samples):
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(array.array("h", (int(max(-1.0, min(1.0, x)) * 32000) for x in samples)).tobytes())


def render(line, take, workdir, bed):
    """The take through the radio (and the bed under it), as a mono WAV in `workdir`."""
    out = workdir / f"{line}.wav"
    inputs = ["-i", str(take)]
    graph = f"[0:a]aformat=channel_layouts=mono,aresample={SR},{TRIM}{RADIO}[voice];{HISS}[hiss];" \
            "[voice][hiss]amix=inputs=2:duration=first:normalize=0[radio]"
    if bed:
        bed_wav = workdir / f"{line}_bed.wav"
        write_wav(bed_wav, bellow())
        inputs += ["-i", str(bed_wav)]
        graph += ";[1:a]volume=-4dB[bed];[radio][bed]amix=inputs=2:duration=longest:normalize=0[out]"
    else:
        graph += ";[radio]anull[out]"
    cmd = ["ffmpeg", "-hide_banner", "-nostats", "-loglevel", "error", "-y", *inputs,
           "-filter_complex", graph, "-map", "[out]", "-ac", "1", "-ar", str(SR), "-c:a", "pcm_s16le", str(out)]
    result = subprocess.run(cmd, capture_output=True, text=True)
    if result.returncode != 0:
        sys.exit(f"{line}: ffmpeg failed\n{result.stderr}")
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("takes", nargs="?", type=pathlib.Path, help="the folder of takes, one <line>.wav per line")
    parser.add_argument("lines", nargs="*", help="lines to process (default: every line with a take)")
    parser.add_argument("--list", action="store_true", help="print the lines and what each says today")
    parser.add_argument("--keep", type=pathlib.Path, help="also copy each filtered WAV here")
    parser.add_argument("--render-only", action="store_true", help="filter the takes (needs --keep) without touching assets/")
    parser.add_argument("--no-bed", action="store_true", help="leave the bellow out from under the Sapper's warning")
    args = parser.parse_args()
    if args.list:
        for line, (slot, says) in LINES.items():
            print(f"{line:16} {slot:38} {says}")
        return
    if args.takes is None:
        parser.error("give the folder of takes (or --list)")
    if not args.takes.is_dir():
        sys.exit(f"{args.takes} isn't a folder")
    if args.render_only and not args.keep:
        parser.error("--render-only needs --keep DIR")
    if shutil.which("ffmpeg") is None:
        sys.exit("ffmpeg isn't installed")
    unknown = [line for line in args.lines if line not in LINES]
    if unknown:
        sys.exit(f"no line called {', '.join(unknown)}; see --list")

    wanted = args.lines or list(LINES)
    takes = {line: find_take(args.takes, line) for line in wanted}
    for line, take in takes.items():
        if take is None:
            print(f"{line}: no take in {args.takes}, so it keeps its espeak line", file=sys.stderr)
    takes = {line: take for line, take in takes.items() if take is not None}
    if not takes:
        sys.exit("no takes to process")
    if args.keep:
        args.keep.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory() as tmp:
        for line, take in takes.items():
            bed = line in BEDDED and not args.no_bed
            filtered = render(line, take, pathlib.Path(tmp), bed)
            if args.keep:
                shutil.copy(filtered, args.keep / filtered.name)
            if args.render_only:
                print(f"rendered {line}")
                continue
            slot, says = LINES[line]
            notes = (
                f"\"{says}\" (or the dev's own words): the dev's own recording, released as CC0; "
                f"radio filter by tools/audio/announcer.py{' with the bellow under it' if bed else ''}, "
                "normalised to -20 LUFS (ui), mono, OGG q4 by tools/audio/process.py"
            )
            cmd = [sys.executable, str(HERE / "process.py"), str(filtered), slot, "--group", "ui", "--mono",
                   "--source", SOURCE, "--licence", LICENCE, "--name", f"{slot.rsplit('/', 1)[-1]}, recorded for this project",
                   "--notes", notes, "--plain"]
            result = subprocess.run(cmd, capture_output=True, text=True)
            if result.returncode != 0:
                sys.exit(f"{line}: process.py failed\n{result.stdout}{result.stderr}")
            print(result.stdout.strip())


main()
