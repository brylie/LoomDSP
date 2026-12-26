//! `core.logic.value-queue` (MT-LOGIC-08): stores values and gives them back,
//! oldest first or newest first. Spec: `docs/design/control-modules.md`,
//! Value Queue.

use kudelma_core::signal::{EdgeDetector, trigger};
use kudelma_core::{
    Channels, Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec,
    ProcessContext, SignalType, Widget, param_index,
};

/// The most values a Value Queue holds: the top of `size`.
const CAPACITY: usize = 64;

/// One trigger input of the Value Queue.
const fn trigger_input(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::Downmix,
    }
}

/// One gate output of the Value Queue.
const fn gate_output(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// `core.logic.value-queue` (MT-LOGIC-08): a queue or a stack of values.
pub static VALUE_STACK: ModuleDescriptor = ModuleDescriptor {
    id: "core.logic.value-queue",
    version: 1,
    name: "Value Queue",
    category: "Logic",
    family: kudelma_core::Family::LogicAndMath,
    description: "A queue or a stack of values: stores them on a trigger and gives them back on another, oldest first or newest first. On one frame it clears, then pops, then pushes.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Modulation,
            description: "The value a push stores.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        trigger_input("push", "Push", "A rising edge stores the input. A push on a full store is ignored."),
        trigger_input("pop", "Pop", "A rising edge takes a value out to the output. A pop on an empty store changes nothing."),
        trigger_input("clear", "Clear", "A rising edge empties the store. The output keeps its value."),
    ],
    outputs: &[
        PortSpec {
            name: "out",
            label: "Out",
            signal: SignalType::Modulation,
            description: "The last value popped, held until the next pop. It starts at 0.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        gate_output("empty", "Empty", "High while the store holds no values."),
        gate_output("full", "Full", "High while the store holds `size` values or more, so a push is ignored."),
    ],
    params: &[
        ParamSpec {
            name: "order",
            label: "Order",
            description: "Queue: a pop takes the oldest value. Stack: a pop takes the newest. Changing it keeps the values.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Queue", "Stack"]),
        ParamSpec {
            name: "size",
            label: "Size",
            description: "How many values the store takes. Lowering it loses nothing: pushes wait until pops bring the count below it.",
            min: 1.0,
            max: CAPACITY as f32,
            default: 8.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
    ],
    role: ModuleRole::Dsp(|_| Box::new(ValueStack::new())),
    panel: Panel::new(9, 3, &[
            Widget::two_way(0, 0, "order"),
            Widget::number(6, 0, "size").wide(3),
        ]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// State for `core.logic.value-queue`: a ring of values, whose oldest is at
/// `head`, and the value at the output.
#[derive(Clone)]
pub(crate) struct ValueStack {
    stack: bool,
    size: usize,
    values: [f32; CAPACITY],
    head: usize,
    count: usize,
    out: f32,
    push: EdgeDetector,
    pop: EdgeDetector,
    clear: EdgeDetector,
}

impl ValueStack {
    pub(crate) const ORDER: usize = param_index!(VALUE_STACK, "order");
    pub(crate) const SIZE: usize = param_index!(VALUE_STACK, "size");

    /// An empty Queue of 8, with 0 at the output.
    fn new() -> Self {
        Self {
            stack: false,
            size: 8,
            values: [0.0; CAPACITY],
            head: 0,
            count: 0,
            out: 0.0,
            push: EdgeDetector::new(),
            pop: EdgeDetector::new(),
            clear: EdgeDetector::new(),
        }
    }

    /// A size from a value of the `size` parameter.
    fn size_from(value: f32) -> usize {
        value.round().clamp(1.0, CAPACITY as f32) as usize
    }

    /// Takes the oldest value (Queue) or the newest (Stack) to the output, if
    /// there is one.
    fn take(&mut self, stack: bool) {
        if self.count == 0 {
            return;
        }
        if stack {
            self.out = self.values[(self.head + self.count - 1) % CAPACITY];
        } else {
            self.out = self.values[self.head];
            self.head = (self.head + 1) % CAPACITY;
        }
        self.count -= 1;
    }

    /// Stores `value` after the newest, unless the store holds `size` or more.
    fn store(&mut self, value: f32, size: usize) {
        if self.count < size {
            self.values[(self.head + self.count) % CAPACITY] = value;
            self.count += 1;
        }
    }
}

impl Module for ValueStack {
    /// Takes the running state of another instance, with its store, so a new
    /// right side starts with the left side's values (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (order, size) = (io.param(Self::ORDER), io.param(Self::SIZE));
        let ([input, push, pop, clear], [out, empty, full]) = io.split::<4, 3>();
        for i in 0..out.len() {
            let stack = order.map_or(i, self.stack, |v| v >= 0.5);
            let size = size.map_or(i, self.size, Self::size_from);
            // Clear, then pop, then push (spec): a full Queue with one clock on
            // both pop and push is a fixed delay of `size` events.
            if self.clear.rising(clear[i]) {
                self.count = 0;
                self.head = 0;
            }
            if self.pop.rising(pop[i]) {
                self.take(stack);
            }
            if self.push.rising(push[i]) {
                self.store(input[i], size);
            }
            out[i] = self.out;
            empty[i] = trigger(self.count == 0);
            full[i] = trigger(self.count >= size);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::ORDER => self.stack = value >= 0.5,
            Self::SIZE => self.size = Self::size_from(value),
            _ => {}
        }
    }

    /// Empty, with 0 at the output.
    fn reset(&mut self) {
        self.count = 0;
        self.head = 0;
        self.out = 0.0;
        self.push.reset();
        self.pop.reset();
        self.clear.reset();
    }
}
