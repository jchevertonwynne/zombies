//! The sandbox a Map's Scripts run in: one `piccolo` Lua VM per Run, fed [`ScriptEvent`]s and
//! giving back [`ScriptEffect`]s (ADR 0013). Nothing here knows about Bevy.
//!
//! What a Script can reach is only what is put in its globals: Lua's `string`, `table`, `math`
//! (without `random`) and `coroutine` libraries, the base functions (without `collectgarbage`) and
//! the `game` table. There is no `io`, `os`, `require`, `load` or `print`, so a Script can't read or
//! write a file, open a socket, read a clock or the time of day, or load other code.
//!
//! Every run of Lua (the Scripts' own top level when the Run starts, then each event) has a fuel
//! budget and the VM a memory cap, checked as it goes. A Script that errors or goes over either is
//! broken: the event's effects are thrown away and the VM is never run again this Run. The Run goes
//! on without it.
//!
//! Memory is capped two ways: between slices of fuel, and inside the VM, where piccolo (vendored
//! with one patch, `vendor/piccolo`) refuses a string concatenation that would pass the cap before
//! allocating it. Concatenation is the one instruction that allocates in bulk (the library has
//! no `string.rep` or `format`), so a doubling string errors instead of exhausting the Host.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use piccolo::{Callback, CallbackReturn, Closure, Context, Executor, Fuel, Function, IntoValue, Lua, StashedExecutor, StashedFunction, Table, Value};

/// The most bytes one Script may be.
pub const MAX_SCRIPT_BYTES: usize = 256 * 1024;
/// The fuel (about one per Lua instruction) one run of Lua may burn: the Scripts' top level when
/// the Run starts, or one event.
pub const FUEL_PER_RUN: i64 = 1_000_000;
/// How much memory the VM may hold, everything the Scripts made included.
pub const MEMORY_CAP: usize = 32 * 1024 * 1024;
/// The fuel run between checks of the budget and the memory cap.
const FUEL_PER_SLICE: i32 = 1024;
/// The most Points one `game.award_points` may give.
pub const MAX_AWARD: i64 = 10_000;
/// The most effects one event may make.
pub const MAX_EFFECTS: usize = 64;

/// Something that happened in the Run, as a Script hears it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptEvent {
    /// Round `round` has begun: `game.on("round_started", function(round) ... end)`.
    RoundStarted { round: u32 },
    /// A Door was bought for `price` Points: `game.on("door_bought", function(price) ... end)`.
    DoorBought { price: u64 },
    /// The Power came on: `game.on("power_on", function() ... end)`.
    PowerOn,
    /// A Zombie died: `game.on("zombie_killed", function(headshot) ... end)`.
    ZombieKilled { headshot: bool },
    /// A Player walked into the Zone called `zone`: `game.on("zone_entered", function(zone) ... end)`.
    /// Told when a Player's Zone changes, not when the Run puts them in the first one.
    ZoneEntered { zone: &'static str },
    /// A Buyable was used (bought, or pressed like the Power Switch): `game.on("buyable_used",
    /// function(price) ... end)`, `price` 0 when it has none. A Door bought is this and `door_bought`.
    BuyableUsed { price: u64 },
}

impl ScriptEvent {
    /// The name a Script listens for it by.
    pub fn name(self) -> &'static str {
        match self {
            ScriptEvent::RoundStarted { .. } => "round_started",
            ScriptEvent::DoorBought { .. } => "door_bought",
            ScriptEvent::PowerOn => "power_on",
            ScriptEvent::ZombieKilled { .. } => "zombie_killed",
            ScriptEvent::ZoneEntered { .. } => "zone_entered",
            ScriptEvent::BuyableUsed { .. } => "buyable_used",
        }
    }
}

/// The names `game.on` accepts.
const EVENTS: &[&str] = &["round_started", "door_bought", "power_on", "zombie_killed", "zone_entered", "buyable_used"];

/// The sounds `game.play_sound` knows, by name: the game's own cues for a Round beginning or
/// ending, an offer and so on, which every machine has. (A Map's own sound assets come later.)
pub const SOUNDS: &[&str] = &["round_start", "round_end", "boon_offer", "pact_offer", "offer_pick", "game_over"];
/// The most characters one `game.show_text` may show.
pub const MAX_TEXT_CHARS: usize = 120;

/// Something a Script asks of the Run. The Host carries it out as it would the same thing done
/// any other way, so in Co-op every machine sees it through what the Host already sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptEffect {
    /// `game.award_points(amount)`: every Player is paid `amount` Points, as a bonus.
    AwardPoints(u64),
    /// `game.open_all_doors()`: every Door still shut opens, free, as the Open All Doors Cheat
    /// does, and the Doors' state is already what the Host tells every client.
    OpenAllDoors,
    /// `game.switch_power_on()`: the Power comes on, as the Cheat does; clients are told `PowerOn`.
    SwitchPowerOn,
    /// `game.spawn_zombies(count)`: `count` ordinary Zombies enter through a Barrier in an Active
    /// Zone, outside the Horde and the Alive Cap. Zombies are in every client's snapshot.
    SpawnZombies(u8),
    /// `game.show_text(text)`: every Player reads a line of up to `MAX_TEXT_CHARS` characters
    /// across the top of the screen for a few seconds. Told to clients as `WorldEvent::ScriptText`.
    ShowText(String),
    /// `game.play_sound(name)`: every Player hears the sound called `name` (one of `SOUNDS`).
    /// Told to clients as `WorldEvent::ScriptSound`.
    PlaySound(&'static str),
    /// `game.play_sound(hash)`: every Player hears one of the Map's own sound assets, named by its
    /// hash (or the start of it, at least `MIN_HASH_CHARS` characters). The Host finds it; a hash
    /// the Map doesn't hold is logged and nothing plays. Told to clients as
    /// `WorldEvent::ScriptAssetSound`, by its place among the Map's sounds.
    PlayAsset(String),
    /// `game.set_door_price(zone_a, zone_b, price)`: every bought Door joining the two Zones (by
    /// name, either way round) costs `price` from now on. Told to clients as `WorldEvent::DoorTuned`.
    DoorPrice { a: String, b: String, price: u32 },
    /// `game.set_door_enabled(zone_a, zone_b, on)`: those Doors can (or, off, can't) be bought:
    /// the Use key buzzes. Told to clients as `WorldEvent::DoorTuned`.
    DoorEnabled { a: String, b: String, on: bool },
}

/// The dearest a Script may make a Door.
pub const MAX_DOOR_PRICE: i64 = 100_000;
/// The fewest characters of a sound asset's hash `game.play_sound` takes.
pub const MIN_HASH_CHARS: usize = 8;
/// The most characters of a Zone's name a Script may give.
const MAX_ZONE_NAME: usize = 64;

/// The most Zombies one `game.spawn_zombies` may bring.
pub const MAX_SPAWN: i64 = 8;

/// Why a Script stopped.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ScriptError {
    #[error("{0} is over the cap of {MAX_SCRIPT_BYTES} bytes")]
    TooBig(String),
    #[error("{0} isn't UTF-8 text")]
    NotText(String),
    #[error("{script} doesn't compile: {why}")]
    Compile { script: String, why: String },
    #[error("a Script failed: {0}")]
    Runtime(String),
    #[error("a Script ran too long (over {FUEL_PER_RUN} fuel)")]
    TooLong,
    #[error("the Scripts held too much memory (over {MEMORY_CAP} bytes)")]
    OutOfMemory,
    #[error("the Scripts stopped earlier in the Run")]
    Broken,
}

/// Whether `source` is a Script that compiles: within the size cap, UTF-8 and Lua. Nothing of it
/// runs, so every machine may check a Map it was sent.
pub fn check_source(name: &str, source: &[u8]) -> Result<(), ScriptError> {
    if source.len() > MAX_SCRIPT_BYTES {
        return Err(ScriptError::TooBig(name.to_string()));
    }
    if std::str::from_utf8(source).is_err() {
        return Err(ScriptError::NotText(name.to_string()));
    }
    let mut lua = Lua::empty();
    lua.enter(|ctx| Closure::load(ctx, Some(name), source).map(|_| ()))
        .map_err(|why| ScriptError::Compile { script: name.to_string(), why: why.to_string() })
}

/// What the `game` table is built from: the hidden list of handlers and the one Rust function a
/// Script reaches, passed in as `...` so no global ever names it. It gives back the dispatcher the
/// Host calls for each event, which no Script can reach.
const PRELUDE: &str = r#"
local fx, events = ...
local handlers = {}
game = {}
function game.on(event, handler)
  if type(event) ~= "string" or not events[event] then
    error("game.on: there is no event called " .. tostring(event))
  end
  if type(handler) ~= "function" then
    error("game.on: the handler for " .. event .. " isn't a function")
  end
  local list = handlers[event]
  if list == nil then
    list = {}
    handlers[event] = list
  end
  list[#list + 1] = handler
end
game.award_points = fx.award_points
game.open_all_doors = fx.open_all_doors
game.switch_power_on = fx.switch_power_on
game.spawn_zombies = fx.spawn_zombies
game.show_text = fx.show_text
game.play_sound = fx.play_sound
game.set_door_price = fx.set_door_price
game.set_door_enabled = fx.set_door_enabled
game.random = fx.random
return function(event, ...)
  local list = handlers[event]
  if list ~= nil then
    for i = 1, #list do
      list[i](...)
    end
  end
end
"#;

/// A Run's Scripts, loaded and running in their sandbox. `!Send`: it lives on the Host's main
/// thread.
pub struct ScriptHost {
    lua: Lua,
    /// The prelude's dispatcher: `dispatch(event_name, args...)`.
    dispatch: StashedFunction,
    /// What the running event has asked for so far.
    effects: Rc<RefCell<Vec<ScriptEffect>>>,
    broken: bool,
}

impl std::fmt::Debug for ScriptHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScriptHost").field("broken", &self.broken).finish_non_exhaustive()
    }
}

impl ScriptHost {
    /// A sandbox with `scripts` (each a name and its source) run in order, each to the end of its
    /// top level, where it says which events it listens to. Effects asked for there are refused:
    /// there is nothing to answer yet.
    pub fn load<'a>(scripts: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> Result<Self, ScriptError> {
        Self::load_seeded(scripts, 0)
    }

    /// As `load`, with `game.random` drawing from `seed`: the same seed and events give the same
    /// numbers, and so the same effects.
    pub fn load_seeded<'a>(scripts: impl IntoIterator<Item = (&'a str, &'a [u8])>, seed: u64) -> Result<Self, ScriptError> {
        let mut lua = Lua::empty();
        let effects: Rc<RefCell<Vec<ScriptEffect>>> = Rc::default();
        lua.enter(|ctx| sandbox(ctx));

        let asked = effects.clone();
        let rng = Rc::new(Cell::new(seed));
        let prelude = lua
            .try_enter(|ctx| {
                let fx = Table::new(&ctx);
                fx.set(
                    ctx,
                    "award_points",
                    effect(ctx, &asked, |ctx, stack| {
                        let amount = stack.consume::<Value>(ctx).map_err(|why| why.to_string())?;
                        match whole(amount).filter(|n| (1..=MAX_AWARD).contains(n)) {
                            Some(n) => Ok(ScriptEffect::AwardPoints(n as u64)),
                            None => Err(format!("game.award_points wants a whole number from 1 to {MAX_AWARD}")),
                        }
                    }),
                )?;
                fx.set(ctx, "open_all_doors", effect(ctx, &asked, |_, _| Ok(ScriptEffect::OpenAllDoors)))?;
                fx.set(ctx, "switch_power_on", effect(ctx, &asked, |_, _| Ok(ScriptEffect::SwitchPowerOn)))?;
                fx.set(
                    ctx,
                    "spawn_zombies",
                    effect(ctx, &asked, |ctx, stack| {
                        let count = stack.consume::<Value>(ctx).map_err(|why| why.to_string())?;
                        match whole(count).filter(|n| (1..=MAX_SPAWN).contains(n)) {
                            Some(n) => Ok(ScriptEffect::SpawnZombies(n as u8)),
                            None => Err(format!("game.spawn_zombies wants a whole number from 1 to {MAX_SPAWN}")),
                        }
                    }),
                )?;
                fx.set(
                    ctx,
                    "show_text",
                    effect(ctx, &asked, |ctx, stack| {
                        let wrong = || format!("game.show_text wants a string of 1 to {MAX_TEXT_CHARS} characters");
                        let Value::String(text) = stack.consume::<Value>(ctx).map_err(|why| why.to_string())? else { return Err(wrong()) };
                        let text = std::str::from_utf8(text.as_bytes()).map_err(|_| wrong())?;
                        if text.is_empty() || text.chars().count() > MAX_TEXT_CHARS || text.chars().any(char::is_control) {
                            return Err(wrong());
                        }
                        Ok(ScriptEffect::ShowText(text.to_string()))
                    }),
                )?;
                fx.set(
                    ctx,
                    "play_sound",
                    effect(ctx, &asked, |ctx, stack| {
                        let wrong = || format!("game.play_sound wants one of: {}, or the hash of one of the Map's sounds", SOUNDS.join(", "));
                        let Value::String(name) = stack.consume::<Value>(ctx).map_err(|why| why.to_string())? else { return Err(wrong()) };
                        if let Some(&sound) = SOUNDS.iter().find(|sound| sound.as_bytes() == name.as_bytes()) {
                            return Ok(ScriptEffect::PlaySound(sound));
                        }
                        let hash = std::str::from_utf8(name.as_bytes()).map_err(|_| wrong())?;
                        if (MIN_HASH_CHARS..=128).contains(&hash.len()) && hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                            Ok(ScriptEffect::PlayAsset(hash.to_ascii_lowercase()))
                        } else {
                            Err(wrong())
                        }
                    }),
                )?;
                fx.set(
                    ctx,
                    "set_door_price",
                    effect(ctx, &asked, |ctx, stack| {
                        let wrong = || format!("game.set_door_price wants two Zone names and a whole price from 0 to {MAX_DOOR_PRICE}");
                        let (a, b, price): (Value, Value, Value) = stack.consume(ctx).map_err(|why| why.to_string())?;
                        let (a, b) = (zone_name(a).ok_or_else(wrong)?, zone_name(b).ok_or_else(wrong)?);
                        match whole(price).filter(|n| (0..=MAX_DOOR_PRICE).contains(n)) {
                            Some(price) => Ok(ScriptEffect::DoorPrice { a, b, price: price as u32 }),
                            None => Err(wrong()),
                        }
                    }),
                )?;
                fx.set(
                    ctx,
                    "set_door_enabled",
                    effect(ctx, &asked, |ctx, stack| {
                        let wrong = || "game.set_door_enabled wants two Zone names and true or false".to_string();
                        let (a, b, on): (Value, Value, Value) = stack.consume(ctx).map_err(|why| why.to_string())?;
                        let (a, b) = (zone_name(a).ok_or_else(wrong)?, zone_name(b).ok_or_else(wrong)?);
                        match on {
                            Value::Boolean(on) => Ok(ScriptEffect::DoorEnabled { a, b, on }),
                            _ => Err(wrong()),
                        }
                    }),
                )?;
                let rng = rng.clone();
                fx.set(
                    ctx,
                    "random",
                    Callback::from_fn(&ctx, move |ctx, _, mut stack| {
                        let upto: Option<Value> = stack.consume(ctx)?;
                        let draw = next_random(&rng);
                        let value = match upto {
                            None | Some(Value::Nil) => Value::Number((draw >> 11) as f64 / (1u64 << 53) as f64),
                            Some(upto) => match whole(upto).filter(|n| *n >= 1) {
                                Some(n) => Value::Integer(1 + (draw % n as u64) as i64),
                                None => return Err("game.random wants nothing, or a whole number from 1".into_value(ctx).into()),
                            },
                        };
                        stack.replace(ctx, value);
                        Ok(CallbackReturn::Return)
                    }),
                )?;
                let events = Table::new(&ctx);
                for &event in EVENTS {
                    events.set(ctx, event, true)?;
                }
                let closure = Closure::load(ctx, Some("prelude"), PRELUDE.as_bytes())?;
                Ok(ctx.stash(Executor::start(ctx, closure.into(), (fx, events))))
            })
            .map_err(|why| ScriptError::Runtime(why.to_string()))?;
        step_to_end(&mut lua, &prelude)?;
        let dispatch = lua
            .try_enter(|ctx| {
                let dispatch: Function = ctx.fetch(&prelude).take_result(ctx)??;
                Ok(ctx.stash(dispatch))
            })
            .map_err(|why| ScriptError::Runtime(why.to_string()))?;

        let mut host = Self { lua, dispatch, effects, broken: false };
        for (name, source) in scripts {
            check_source(name, source)?;
            let top = host
                .lua
                .try_enter(|ctx| {
                    let closure = Closure::load(ctx, Some(name), source)?;
                    Ok(ctx.stash(Executor::start(ctx, closure.into(), ())))
                })
                .map_err(|why| ScriptError::Compile { script: name.to_string(), why: why.to_string() })?;
            host.finish(&top)?;
            if !std::mem::take(&mut *host.effects.borrow_mut()).is_empty() {
                return Err(ScriptError::Runtime(format!("{name} asked for an effect before the Run began")));
            }
        }
        Ok(host)
    }

    /// Whether a Script has stopped this Run.
    #[cfg_attr(not(test), allow(dead_code, reason = "the plugin drops a broken VM; tests ask"))]
    pub fn is_broken(&self) -> bool {
        self.broken
    }

    /// Tells the Scripts that `event` happened, and gives back what they asked for, in the order
    /// they asked. All or nothing: a Script that fails part way asks for nothing, and is broken.
    pub fn fire(&mut self, event: ScriptEvent) -> Result<Vec<ScriptEffect>, ScriptError> {
        if self.broken {
            return Err(ScriptError::Broken);
        }
        self.effects.borrow_mut().clear();
        let dispatch = &self.dispatch;
        let call = self.lua.enter(|ctx| {
            let dispatch = ctx.fetch(dispatch);
            let executor = match event {
                ScriptEvent::RoundStarted { round } => Executor::start(ctx, dispatch, (event.name(), i64::from(round))),
                ScriptEvent::DoorBought { price } => Executor::start(ctx, dispatch, (event.name(), price as i64)),
                ScriptEvent::PowerOn => Executor::start(ctx, dispatch, (event.name(),)),
                ScriptEvent::ZombieKilled { headshot } => Executor::start(ctx, dispatch, (event.name(), headshot)),
                ScriptEvent::ZoneEntered { zone } => Executor::start(ctx, dispatch, (event.name(), zone)),
                ScriptEvent::BuyableUsed { price } => Executor::start(ctx, dispatch, (event.name(), price as i64)),
            };
            ctx.stash(executor)
        });
        self.finish(&call)?;
        Ok(std::mem::take(&mut *self.effects.borrow_mut()))
    }

    /// Runs `executor` to its end within the budget, marking the VM broken if it fails.
    fn finish(&mut self, executor: &StashedExecutor) -> Result<(), ScriptError> {
        let done = step_to_end(&mut self.lua, executor).and_then(|()| {
            self.lua
                .try_enter(|ctx| ctx.fetch(executor).take_result::<piccolo::Variadic<Vec<Value>>>(ctx)?.map(|_| ()))
                .map_err(|why| {
                    let why = why.to_string();
                    if why.contains("past the memory limit") { ScriptError::OutOfMemory } else { ScriptError::Runtime(why) }
                })
        });
        if done.is_err() {
            self.broken = true;
            self.effects.borrow_mut().clear();
        }
        done
    }
}

/// A Zone's name from a Script's argument: a non-empty string of at most `MAX_ZONE_NAME` characters.
fn zone_name(value: Value) -> Option<String> {
    let Value::String(name) = value else { return None };
    let name = std::str::from_utf8(name.as_bytes()).ok()?;
    (!name.is_empty() && name.chars().count() <= MAX_ZONE_NAME).then(|| name.to_string())
}

/// A Lua number that is a whole number, as one.
fn whole(value: Value) -> Option<i64> {
    match value {
        Value::Integer(n) => Some(n),
        Value::Number(n) if n.fract() == 0.0 && n.abs() <= 1e15 => Some(n as i64),
        _ => None,
    }
}

/// The next number from the Script's own generator (splitmix64): the same seed gives the same run.
fn next_random(state: &Cell<u64>) -> u64 {
    let next = state.get().wrapping_add(0x9E37_79B9_7F4A_7C15);
    state.set(next);
    let mut z = next;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A `game` function that records one effect: `make` reads the arguments and builds it, or says
/// what was wrong. It is refused past `MAX_EFFECTS` in one event.
fn effect<'gc>(
    ctx: Context<'gc>,
    asked: &Rc<RefCell<Vec<ScriptEffect>>>,
    make: impl Fn(Context<'gc>, &mut piccolo::Stack<'gc, '_>) -> Result<ScriptEffect, String> + 'static,
) -> Callback<'gc> {
    let asked = asked.clone();
    Callback::from_fn(&ctx, move |ctx, _, mut stack| {
        let effect = make(ctx, &mut stack).map_err(|why| piccolo::Error::from(why.into_value(ctx)))?;
        stack.clear();
        let mut asked = asked.borrow_mut();
        if asked.len() >= MAX_EFFECTS {
            return Err(format!("an event may ask for at most {MAX_EFFECTS} effects").into_value(ctx).into());
        }
        asked.push(effect);
        Ok(CallbackReturn::Return)
    })
}

/// The globals a Script sees: the parts of Lua's standard library that touch nothing outside the
/// VM, and nothing that differs from one machine or run to the next.
fn sandbox(ctx: Context<'_>) {
    use piccolo::stdlib::{load_base, load_coroutine, load_math, load_string, load_table};
    load_base(ctx);
    load_coroutine(ctx);
    load_math(ctx);
    load_string(ctx);
    load_table(ctx);
    // Lets a Script start the collector at will; nothing it needs.
    ctx.set_global("collectgarbage", Value::Nil).unwrap();
    // Seeded from the machine's entropy, so two runs of one Script would differ. The game's own
    // random numbers can be given later, from the Run's seed.
    if let Value::Table(math) = ctx.get_global("math") {
        math.set(ctx, "random", Value::Nil).unwrap();
        math.set(ctx, "randomseed", Value::Nil).unwrap();
    }
}

/// Steps `executor` to its end, a slice at a time, stopping it if it burns more than
/// `FUEL_PER_RUN` or the VM holds more than `MEMORY_CAP`. Its result is left in it.
fn step_to_end(lua: &mut Lua, executor: &StashedExecutor) -> Result<(), ScriptError> {
    // Our patched piccolo refuses a concatenation that would take the VM past the cap before it
    // allocates it, which the check between slices can't (#734). Per thread; put back after.
    piccolo::set_concat_memory_limit(MEMORY_CAP);
    let done = step_slices(lua, executor);
    piccolo::set_concat_memory_limit(usize::MAX);
    done
}

fn step_slices(lua: &mut Lua, executor: &StashedExecutor) -> Result<(), ScriptError> {
    let mut burnt: i64 = 0;
    loop {
        let mut fuel = Fuel::with(FUEL_PER_SLICE);
        let done = lua.enter(|ctx| ctx.fetch(executor).step(ctx, &mut fuel));
        burnt += i64::from(FUEL_PER_SLICE) - i64::from(fuel.remaining());
        if lua.total_memory() > MEMORY_CAP {
            return Err(ScriptError::OutOfMemory);
        }
        if done {
            break;
        }
        if burnt > FUEL_PER_RUN {
            return Err(ScriptError::TooLong);
        }
    }
    Ok(())
}
