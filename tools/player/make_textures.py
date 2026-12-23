"""Makes the Player body's colour maps (skin, tee, cargo trousers) from the official CC0 MakeHuman maps,
worn and dusty but alive: none of the Zombies' rot or blood. Writes PNGs for `texpack` (see `build.sh`):

    blender -b --python tools/player/make_textures.py -- --packs <dir> --out <dir>
"""

import os
import sys

import bpy
import numpy as np

SIZE = 1024


def load(path):
    image = bpy.data.images.load(path)
    image.colorspace_settings.name = "Non-Color"
    image.scale(SIZE, SIZE)
    pixels = np.empty(SIZE * SIZE * 4, dtype=np.float32)
    image.pixels.foreach_get(pixels)
    return pixels.reshape(SIZE, SIZE, 4)[:, :, :3].copy()


def save(path, rgb):
    image = bpy.data.images.new(os.path.basename(path), SIZE, SIZE, alpha=False)
    image.colorspace_settings.name = "Non-Color"
    rgba = np.ones((SIZE, SIZE, 4), dtype=np.float32)
    rgba[:, :, :3] = np.clip(rgb, 0.0, 1.0)
    image.pixels.foreach_set(rgba.ravel())
    image.filepath_raw = path
    image.file_format = "PNG"
    image.save()


def cloth(rgb, tint, rng):
    """`rgb`'s weave and folds, dyed `tint`, with a little uneven dust."""
    grey = rgb.mean(axis=2, keepdims=True)
    grey = grey / max(1e-3, float(np.median(grey)))
    coarse = np.kron(rng.random((32, 32), dtype=np.float32), np.ones((SIZE // 32, SIZE // 32), dtype=np.float32))
    for _ in range(3):
        for axis in (0, 1):
            coarse = sum(np.roll(coarse, k, axis=axis) for k in range(-16, 17, 4)) / 9
    return np.clip(grey, 0.3, 1.6) * np.array(tint, dtype=np.float32) * (0.85 + 0.3 * coarse[:, :, None])


def main():
    argv = sys.argv[sys.argv.index("--") + 1 :]
    a = {argv[i].lstrip("-"): argv[i + 1] for i in range(0, len(argv), 2)}
    os.makedirs(a["out"], exist_ok=True)
    rng = np.random.default_rng(134)
    from_pack = lambda rel: load(os.path.join(a["packs"], rel))
    save(os.path.join(a["out"], "skin.png"), from_pack("skins/blindsaypatten_uniform_skin_texture/skin_texture.png") * 0.88)
    save(os.path.join(a["out"], "shirt.png"), cloth(from_pack("clothes/toigo_basic_tucked_t-shirt/T-shirt_basic.png"), (0.36, 0.37, 0.27), rng))
    save(os.path.join(a["out"], "pants.png"), cloth(from_pack("clothes/cortu_cargo_pants/cargo_pants_diff.png"), (0.33, 0.3, 0.22), rng))
    save(os.path.join(a["out"], "opaque.png"), np.ones((SIZE, SIZE, 3), dtype=np.float32))


main()
