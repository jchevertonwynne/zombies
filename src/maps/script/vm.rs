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

use std::cell::RefCell;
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
}

impl ScriptEvent {
    /// The name a Script listens for it by.
    pub fn name(self) -> &'static str {
        match self {
            ScriptEvent::RoundStarted { .. } => "round_started",
        }
    }
}

/// The names `game.on` accepts.
const EVENTS: &[&str] = &["round_started"];

/// Something a Script asks of the Run. The Host carries it out as it would the same thing done
/// any other way, so in Co-op every machine sees it through what the Host already sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptEffect {
    /// `game.award_points(amount)`: every Player is paid `amount` Points, as a bonus.
    AwardPoints(u64),
}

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
local award, events = ...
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
function game.award_points(amount)
  award(amount)
end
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
        let mut lua = Lua::empty();
        let effects: Rc<RefCell<Vec<ScriptEffect>>> = Rc::default();
        lua.enter(|ctx| sandbox(ctx));

        let asked = effects.clone();
        let prelude = lua
            .try_enter(|ctx| {
                let award = Callback::from_fn(&ctx, move |ctx, _, mut stack| {
                    let amount: Value = stack.consume(ctx)?;
                    let amount = match amount {
                        Value::Integer(n) => Some(n),
                        Value::Number(n) if n.fract() == 0.0 && n.abs() <= MAX_AWARD as f64 => Some(n as i64),
                        _ => None,
                    }
                    .filter(|n| (1..=MAX_AWARD).contains(n));
                    let Some(amount) = amount else {
                        return Err(format!("game.award_points wants a whole number from 1 to {MAX_AWARD}").into_value(ctx).into());
                    };
                    let mut asked = asked.borrow_mut();
                    if asked.len() >= MAX_EFFECTS {
                        return Err(format!("an event may ask for at most {MAX_EFFECTS} effects").into_value(ctx).into());
                    }
                    asked.push(ScriptEffect::AwardPoints(amount as u64));
                    Ok(CallbackReturn::Return)
                });
                let events = Table::new(&ctx);
                for &event in EVENTS {
                    events.set(ctx, event, true)?;
                }
                let closure = Closure::load(ctx, Some("prelude"), PRELUDE.as_bytes())?;
                Ok(ctx.stash(Executor::start(ctx, closure.into(), (award, events))))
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
                .map_err(|why| ScriptError::Runtime(why.to_string()))
        });
        if done.is_err() {
            self.broken = true;
            self.effects.borrow_mut().clear();
        }
        done
    }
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
