use crate::display_object::InteractiveObject;
use crate::input::InputEvent;
use crate::string::{AvmString, StringContext};
use enumset::EnumSetType;
use ruffle_macros::istr;
use std::str::FromStr;
use swf::ClipEventFlag;

#[derive(Debug, Clone)]
pub enum PlayerEvent {
    KeyDown {
        key: KeyDescriptor,
    },
    KeyUp {
        key: KeyDescriptor,
    },
    MouseMove {
        x: f64,
        y: f64,
    },
    MouseUp {
        x: f64,
        y: f64,
        button: MouseButton,
    },
    MouseDown {
        x: f64,
        y: f64,
        button: MouseButton,
        index: Option<usize>,
    },
    MouseLeave,
    MouseWheel {
        delta: MouseWheelDelta,
    },
    GamepadButtonDown {
        button: GamepadButton,
    },
    GamepadButtonUp {
        button: GamepadButton,
    },
    TextInput {
        codepoint: char,
    },
    TextControl {
        code: TextControlCode,
    },
    Ime(ImeEvent),
    FocusGained,
    FocusLost,
}

/// The distance scrolled by the mouse wheel.
#[derive(Debug, Clone, Copy)]
pub enum MouseWheelDelta {
    Lines(f64),
    Pixels(f64),
}

impl MouseWheelDelta {
    const MOUSE_WHEEL_SCALE: f64 = 100.0;

    /// Returns the number of lines that this delta represents.
    pub fn lines(self) -> f64 {
        // TODO: Should we always return an integer here?
        match self {
            Self::Lines(delta) => delta,
            Self::Pixels(delta) => delta / Self::MOUSE_WHEEL_SCALE,
        }
    }
}

impl PartialEq for MouseWheelDelta {
    fn eq(&self, rhs: &Self) -> bool {
        match (self, rhs) {
            (Self::Lines(s) | Self::Pixels(s), Self::Lines(r) | Self::Pixels(r))
                if s.is_nan() && r.is_nan() =>
            {
                true
            }
            (Self::Lines(s), Self::Lines(r)) => s == r,
            (Self::Pixels(s), Self::Pixels(r)) => s == r,
            (Self::Pixels(s), Self::Lines(r)) => *s == r * Self::MOUSE_WHEEL_SCALE,
            (Self::Lines(s), Self::Pixels(r)) => s * Self::MOUSE_WHEEL_SCALE == *r,
        }
    }
}

impl Eq for MouseWheelDelta {}

/// Whether this button event was handled by some child.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum ClipEventResult {
    NotHandled,
    Handled,
}

impl From<bool> for ClipEventResult {
    fn from(value: bool) -> Self {
        if value {
            Self::Handled
        } else {
            Self::NotHandled
        }
    }
}

/// An event type that can be handled by a movie clip instance.
///
/// Clip events come in three flavors: broadcast, anycast and targeted. An
/// anycast event is provided to the first `DisplayObject` that claims it, in
/// render list order. Targeted events are sent to a particular object and are
/// lost if not handled by the object. Broadcast events are delivered to all
/// objects in the display list tree.
///
/// These events are consumed both by display objects themselves as well as
/// event handlers in AVM1 and AVM2. These have slightly different event
/// handling semantics:
///
///  * AVM1 delivers broadcasts via `ClipEvent` or system listeners
///  * AVM2 delivers broadcasts to all registered `EventDispatcher`s
///  * Anycast events are not delivered to AVM2
///  * Targeted events are supported and consumed by both VMs
///  * AVM2 additionally supports bubble/capture, which AVM1 and
///    `InteractiveObject` itself does not support
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ClipEvent<'gc> {
    Construct,
    Data,

    /// Mouse moved out of a display object while the primary button is held
    /// down.
    ///
    /// This is a targeted equivalent to `MouseMove` and is available in both
    /// AVM1 and AVM2. In AVM2, it is dispatched identically to `RollOut`, with
    /// the only difference being that the `buttonDown` flag is set to true.
    DragOut {
        to: Option<InteractiveObject<'gc>>,
    },

    /// Mouse moved into of a display object while the primary button is held
    /// down.
    ///
    /// This is a targeted equivalent to `MouseMove` and is available in both
    /// AVM1 and AVM2. In AVM2, it is dispatched identically to `RollOver`,
    /// with the only difference being that the `buttonDown` flag is set to
    /// true.
    DragOver {
        from: Option<InteractiveObject<'gc>>,
    },
    EnterFrame,
    Initialize,
    KeyUp,
    KeyDown,
    KeyPress {
        key_code: ButtonKeyCode,
    },
    Load,

    /// Left mouse button was released.
    ///
    /// This is an anycast event.
    MouseUp,

    /// Right mouse button was released.
    ///
    /// Analogous to [`ClipEvent::MouseUp`], but for right mouse button.
    RightMouseUp,

    /// Middle mouse button was released.
    ///
    /// Analogous to [`ClipEvent::MouseUp`], but for middle mouse button.
    MiddleMouseUp,

    /// Left mouse button was released inside this current display object.
    ///
    /// This is a targeted equivalent to `MouseUp` and corresponds directly to
    /// the AVM2 `mouseUp` event, which has no AVM1 equivalent. The target of
    /// this event is determined by the position of the mouse cursor.
    MouseUpInside,

    /// Right mouse button was released inside this current display object.
    ///
    /// Analogous to [`ClipEvent::MouseUpInside`], but for right mouse button.
    RightMouseUpInside,

    /// Middle mouse button was released inside this current display object.
    ///
    /// Analogous to [`ClipEvent::MouseUpInside`], but for middle mouse button.
    MiddleMouseUpInside,

    /// Left mouse button was pressed.
    ///
    /// This is an anycast event.
    MouseDown,

    /// Right mouse button was pressed.
    ///
    /// Analogous to [`ClipEvent::MouseDown`], but for right mouse button.
    RightMouseDown,

    /// Middle mouse button was pressed.
    ///
    /// Analogous to [`ClipEvent::MouseDown`], but for middle mouse button.
    MiddleMouseDown,

    /// Mouse was moved.
    ///
    /// This is an anycast event.
    MouseMove,

    /// Mouse was moved inside this current display object.
    ///
    /// This is a targeted equivalent to `MouseMove` to support AVM2's
    /// `mouseMove` event, since AVM2 cannot consume anycast events.
    MouseMoveInside,

    /// Left mouse button was pressed inside this current display object.
    ///
    /// This is a targeted equivalent to `MouseDown` and is available in both
    /// AVM1 and AVM2. The target of this event is determined by the position
    /// of the mouse cursor.
    Press {
        /// The index of this click in a click sequence performed in a quick succession.
        ///
        /// For instance the value of 0 indicates it's a single click,
        /// the number of 1 indicates it's a double click, etc.
        index: usize,
    },

    /// Right mouse button was pressed inside this current display object.
    ///
    /// Analogous to [`ClipEvent::Press`], but for right mouse button.
    RightPress,

    /// Middle mouse button was pressed inside this current display object.
    ///
    /// Analogous to [`ClipEvent::Press`], but for middle mouse button.
    MiddlePress,

    /// Mouse moved out of a display object.
    ///
    /// This is a targeted equivalent to `MouseMove` and is available in both
    /// AVM1 and AVM2. Confusingly, it covers both `mouseOut` and `rollOut`,
    /// the difference being that the former bubbles, while the latter only
    /// fires when the cursor has left the parent *and* it's children.
    ///
    /// The parameter `to` is the current object that is now under the cursor.
    RollOut {
        to: Option<InteractiveObject<'gc>>,
    },

    /// Mouse moved into a display object.
    ///
    /// This is a targeted equivalent to `MouseMove` and is available in both
    /// AVM1 and AVM2. Confusingly, it covers both `mouseOver` and `rollOver`,
    /// the difference being that the former bubbles, while the latter only
    /// fires when the cursor has left the parent *and* it's children.
    ///
    /// The parameter `from` is the previous object that was under the cursor
    /// before this one.
    RollOver {
        from: Option<InteractiveObject<'gc>>,
    },

    /// Left mouse button was released inside a previously-pressed display object.
    ///
    /// This is a targeted equivalent to `MouseUp` and is available in both
    /// AVM1 and AVM2. The target of this event is the last target of the
    /// `Press` event.
    Release {
        /// The index of this click, same as the index of the last [`ClipEvent::Press`] event.
        index: usize,
    },

    /// Right mouse button was released inside a previously-pressed display object.
    ///
    /// Analogous to [`ClipEvent::Release`], but for right mouse button.
    RightRelease,

    /// Middle mouse button was released inside a previously-pressed display object.
    ///
    /// Analogous to [`ClipEvent::Release`], but for middle mouse button.
    MiddleRelease,

    /// Left mouse button was released outside a previously-pressed display object.
    ///
    /// This is a targeted equivalent to `MouseUp` and is available in both
    /// AVM1 and AVM2. The target of this event is the last target of the
    /// `Press` event.
    ReleaseOutside,

    /// Right mouse button was released outside a previously-pressed display object.
    ///
    /// Analogous to [`ClipEvent::ReleaseOutside`], but for right mouse button.
    RightReleaseOutside,

    /// Middle mouse button was released outside a previously-pressed display object.
    ///
    /// Analogous to [`ClipEvent::ReleaseOutside`], but for middle mouse button.
    MiddleReleaseOutside,

    Unload,

    /// Mouse wheel was turned over a particular display object.
    ///
    /// This is a targeted event with no anycast equivalent. It is targeted to
    /// any interactive object under the mouse cursor, including the stage
    /// itself. Only AVM2 can receive these events.
    MouseWheel {
        delta: MouseWheelDelta,
    },
}

impl ClipEvent<'_> {
    /// Method names for button event handles.
    pub const BUTTON_EVENT_METHODS: [&'static str; 7] = [
        "onDragOver",
        "onDragOut",
        "onPress",
        "onRelease",
        "onReleaseOutside",
        "onRollOut",
        "onRollOver",
    ];

    pub const BUTTON_EVENT_FLAGS: ClipEventFlag = ClipEventFlag::from_bits_truncate(
        ClipEventFlag::DRAG_OUT.bits()
            | ClipEventFlag::DRAG_OVER.bits()
            | ClipEventFlag::KEY_PRESS.bits()
            | ClipEventFlag::PRESS.bits()
            | ClipEventFlag::ROLL_OUT.bits()
            | ClipEventFlag::ROLL_OVER.bits()
            | ClipEventFlag::RELEASE.bits()
            | ClipEventFlag::RELEASE_OUTSIDE.bits(),
    );

    /// Returns the `swf::ClipEventFlag` corresponding to this event type.
    pub const fn flag(self) -> Option<ClipEventFlag> {
        match self {
            ClipEvent::Construct => Some(ClipEventFlag::CONSTRUCT),
            ClipEvent::Data => Some(ClipEventFlag::DATA),
            ClipEvent::DragOut { .. } => Some(ClipEventFlag::DRAG_OUT),
            ClipEvent::DragOver { .. } => Some(ClipEventFlag::DRAG_OVER),
            ClipEvent::EnterFrame => Some(ClipEventFlag::ENTER_FRAME),
            ClipEvent::Initialize => Some(ClipEventFlag::INITIALIZE),
            ClipEvent::KeyDown => Some(ClipEventFlag::KEY_DOWN),
            ClipEvent::KeyPress { .. } => Some(ClipEventFlag::KEY_PRESS),
            ClipEvent::KeyUp => Some(ClipEventFlag::KEY_UP),
            ClipEvent::Load => Some(ClipEventFlag::LOAD),
            ClipEvent::MouseDown => Some(ClipEventFlag::MOUSE_DOWN),
            ClipEvent::MouseMove => Some(ClipEventFlag::MOUSE_MOVE),
            ClipEvent::MouseUp => Some(ClipEventFlag::MOUSE_UP),
            ClipEvent::Press { .. } => Some(ClipEventFlag::PRESS),
            ClipEvent::RollOut { .. } => Some(ClipEventFlag::ROLL_OUT),
            ClipEvent::RollOver { .. } => Some(ClipEventFlag::ROLL_OVER),
            ClipEvent::Release { .. } => Some(ClipEventFlag::RELEASE),
            ClipEvent::ReleaseOutside => Some(ClipEventFlag::RELEASE_OUTSIDE),
            ClipEvent::Unload => Some(ClipEventFlag::UNLOAD),
            _ => None,
        }
    }

    /// Indicates that the event should be propagated down to children.
    pub const fn propagates(self) -> bool {
        matches!(
            self,
            Self::MouseUp
                | Self::MouseDown
                | Self::MouseMove
                | Self::KeyPress { .. }
                | Self::KeyDown
                | Self::KeyUp
        )
    }

    /// Indicates whether this is an event type used by Buttons (i.e., on that can be used in an `on` handler in Flash).
    pub const fn is_button_event(self) -> bool {
        if let Some(flag) = self.flag() {
            flag.intersects(Self::BUTTON_EVENT_FLAGS)
        } else {
            false
        }
    }

    /// Indicates whether this is a keyboard event type (keyUp, keyDown, keyPress).
    pub const fn is_key_event(self) -> bool {
        matches!(self, Self::KeyDown | Self::KeyUp | Self::KeyPress { .. })
    }

    /// Indicates whether this is a mouse event type.
    ///
    /// This includes all events triggered by mouse input: movement, buttons, wheel, etc.
    pub const fn is_mouse_event(self) -> bool {
        matches!(
            self,
            Self::MouseUp
                | Self::MouseDown
                | Self::MouseMove
                | Self::RightMouseUp
                | Self::RightMouseDown
                | Self::MiddleMouseUp
                | Self::MiddleMouseDown
                | Self::MouseUpInside
                | Self::RightMouseUpInside
                | Self::MiddleMouseUpInside
                | Self::MouseMoveInside
                | Self::MouseWheel { .. }
                | Self::DragOut { .. }
                | Self::DragOver { .. }
                | Self::RollOut { .. }
                | Self::RollOver { .. }
                | Self::Press { .. }
                | Self::RightPress
                | Self::MiddlePress
                | Self::Release { .. }
                | Self::RightRelease
                | Self::MiddleRelease
                | Self::ReleaseOutside
                | Self::RightReleaseOutside
                | Self::MiddleReleaseOutside
        )
    }

    /// Returns the method name of the event handler for this event.
    ///
    /// `ClipEvent::Data` returns `None` rather than `onData` because its behavior
    /// differs from the other events: the method must fire before the SWF-defined
    /// event handler, so we'll explicitly call `onData` in the appropriate places.
    pub fn method_name<'gc>(self, ctx: &StringContext<'gc>) -> Option<AvmString<'gc>> {
        match self {
            ClipEvent::Construct => None,
            ClipEvent::Data => None,
            ClipEvent::DragOut { .. } => Some(istr!(ctx, "onDragOut")),
            ClipEvent::DragOver { .. } => Some(istr!(ctx, "onDragOver")),
            ClipEvent::EnterFrame => Some(istr!(ctx, "onEnterFrame")),
            ClipEvent::Initialize => None,
            ClipEvent::KeyDown => Some(istr!(ctx, "onKeyDown")),
            ClipEvent::KeyPress { .. } => None,
            ClipEvent::KeyUp => Some(istr!(ctx, "onKeyUp")),
            ClipEvent::Load => Some(istr!(ctx, "onLoad")),
            ClipEvent::MouseDown => Some(istr!(ctx, "onMouseDown")),
            ClipEvent::MouseMove => Some(istr!(ctx, "onMouseMove")),
            ClipEvent::MouseUp => Some(istr!(ctx, "onMouseUp")),
            ClipEvent::Press { .. } => Some(istr!(ctx, "onPress")),
            ClipEvent::RollOut { .. } => Some(istr!(ctx, "onRollOut")),
            ClipEvent::RollOver { .. } => Some(istr!(ctx, "onRollOver")),
            ClipEvent::Release { .. } => Some(istr!(ctx, "onRelease")),
            ClipEvent::ReleaseOutside => Some(istr!(ctx, "onReleaseOutside")),
            ClipEvent::Unload => Some(istr!(ctx, "onUnload")),
            _ => None,
        }
    }
}

/// Control inputs to a text field
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
pub enum TextControlCode {
    MoveLeft,
    MoveLeftWord,
    MoveLeftLine,
    MoveLeftDocument,
    MoveRight,
    MoveRightWord,
    MoveRightLine,
    MoveRightDocument,
    SelectLeft,
    SelectLeftWord,
    SelectLeftLine,
    SelectLeftDocument,
    SelectRight,
    SelectRightWord,
    SelectRightLine,
    SelectRightDocument,
    SelectAll,
    Copy,
    Paste,
    Cut,
    Backspace,
    BackspaceWord,
    Enter,
    Delete,
    DeleteWord,
}

impl TextControlCode {
    /// Indicates whether this is an event that edits the text content
    pub fn is_edit_input(self) -> bool {
        matches!(
            self,
            Self::Paste
                | Self::Cut
                | Self::Enter
                | Self::Backspace
                | Self::BackspaceWord
                | Self::Delete
                | Self::DeleteWord
        )
    }
}

/// Input method allows inputting non-Latin characters on a Latin keyboard.
///
/// When IME is enabled, Ruffle will accept [`ImeEvent`]s instead of key events.
/// It allows dynamically changing the inputted text and then committing it at
/// the end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImeEvent {
    /// A new composing text should be set.
    ///
    /// The second parameter is the position of the cursor. When it's `None`,
    /// the cursor should be hidden.
    ///
    /// An empty text indicates that preedit was cleared.
    Preedit(String, Option<(usize, usize)>),

    /// Composition is finished, and the text should be inserted.
    Commit(String),
}

/// Flash virtual keycode.
///
/// See <https://docs.ruffle.rs/en_US/FlashPlatform/reference/actionscript/3/flash/ui/Keyboard.html#summaryTableConstant>
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct KeyCode(u32);

impl KeyCode {
    pub const UNKNOWN: Self = Self(0);
    pub const MOUSE_LEFT: Self = Self(1);
    pub const MOUSE_RIGHT: Self = Self(2);
    pub const MOUSE_MIDDLE: Self = Self(4);
    pub const BACKSPACE: Self = Self(8);
    pub const TAB: Self = Self(9);
    pub const ENTER: Self = Self(13);
    pub const COMMAND: Self = Self(15);
    pub const SHIFT: Self = Self(16);
    pub const CONTROL: Self = Self(17);
    pub const ALT: Self = Self(18);
    pub const PAUSE: Self = Self(19);
    pub const CAPS_LOCK: Self = Self(20);
    pub const NUMPAD: Self = Self(21);
    pub const ESCAPE: Self = Self(27);
    pub const SPACE: Self = Self(32);
    pub const PAGE_UP: Self = Self(33);
    pub const PAGE_DOWN: Self = Self(34);
    pub const END: Self = Self(35);
    pub const HOME: Self = Self(36);
    pub const LEFT: Self = Self(37);
    pub const UP: Self = Self(38);
    pub const RIGHT: Self = Self(39);
    pub const DOWN: Self = Self(40);
    pub const INSERT: Self = Self(45);
    pub const DELETE: Self = Self(46);
    pub const NUMBER_0: Self = Self(48);
    pub const NUMBER_1: Self = Self(49);
    pub const NUMBER_2: Self = Self(50);
    pub const NUMBER_3: Self = Self(51);
    pub const NUMBER_4: Self = Self(52);
    pub const NUMBER_5: Self = Self(53);
    pub const NUMBER_6: Self = Self(54);
    pub const NUMBER_7: Self = Self(55);
    pub const NUMBER_8: Self = Self(56);
    pub const NUMBER_9: Self = Self(57);
    pub const A: Self = Self(65);
    pub const B: Self = Self(66);
    pub const C: Self = Self(67);
    pub const D: Self = Self(68);
    pub const E: Self = Self(69);
    pub const F: Self = Self(70);
    pub const G: Self = Self(71);
    pub const H: Self = Self(72);
    pub const I: Self = Self(73);
    pub const J: Self = Self(74);
    pub const K: Self = Self(75);
    pub const L: Self = Self(76);
    pub const M: Self = Self(77);
    pub const N: Self = Self(78);
    pub const O: Self = Self(79);
    pub const P: Self = Self(80);
    pub const Q: Self = Self(81);
    pub const R: Self = Self(82);
    pub const S: Self = Self(83);
    pub const T: Self = Self(84);
    pub const U: Self = Self(85);
    pub const V: Self = Self(86);
    pub const W: Self = Self(87);
    pub const X: Self = Self(88);
    pub const Y: Self = Self(89);
    pub const Z: Self = Self(90);
    pub const NUMPAD_0: Self = Self(96);
    pub const NUMPAD_1: Self = Self(97);
    pub const NUMPAD_2: Self = Self(98);
    pub const NUMPAD_3: Self = Self(99);
    pub const NUMPAD_4: Self = Self(100);
    pub const NUMPAD_5: Self = Self(101);
    pub const NUMPAD_6: Self = Self(102);
    pub const NUMPAD_7: Self = Self(103);
    pub const NUMPAD_8: Self = Self(104);
    pub const NUMPAD_9: Self = Self(105);
    pub const NUMPAD_MULTIPLY: Self = Self(106);
    pub const NUMPAD_ADD: Self = Self(107);
    pub const NUMPAD_ENTER: Self = Self(108);
    pub const NUMPAD_SUBTRACT: Self = Self(109);
    pub const NUMPAD_DECIMAL: Self = Self(110);
    pub const NUMPAD_DIVIDE: Self = Self(111);
    pub const F1: Self = Self(112);
    pub const F2: Self = Self(113);
    pub const F3: Self = Self(114);
    pub const F4: Self = Self(115);
    pub const F5: Self = Self(116);
    pub const F6: Self = Self(117);
    pub const F7: Self = Self(118);
    pub const F8: Self = Self(119);
    pub const F9: Self = Self(120);
    pub const F10: Self = Self(121);
    pub const F11: Self = Self(122);
    pub const F12: Self = Self(123);
    pub const F13: Self = Self(124);
    pub const F14: Self = Self(125);
    pub const F15: Self = Self(126);
    pub const F16: Self = Self(127); // undocumented
    pub const F17: Self = Self(128); // undocumented
    pub const F18: Self = Self(129); // undocumented
    pub const F19: Self = Self(130); // undocumented
    pub const F20: Self = Self(131); // undocumented
    pub const F21: Self = Self(132); // undocumented
    pub const F22: Self = Self(133); // undocumented
    pub const F23: Self = Self(134); // undocumented
    pub const F24: Self = Self(135); // undocumented
    pub const NUM_LOCK: Self = Self(144);
    pub const SCROLL_LOCK: Self = Self(145);
    pub const SEMICOLON: Self = Self(186);
    pub const EQUAL: Self = Self(187);
    pub const COMMA: Self = Self(188);
    pub const MINUS: Self = Self(189);
    pub const PERIOD: Self = Self(190);
    pub const SLASH: Self = Self(191);
    pub const BACKQUOTE: Self = Self(192);
    pub const LEFTBRACKET: Self = Self(219);
    pub const BACKSLASH: Self = Self(220);
    pub const RIGHTBRACKET: Self = Self(221);
    pub const QUOTE: Self = Self(222);

    #[inline]
    pub const fn from_code(code: u32) -> Self {
        Self(code)
    }

    #[inline]
    pub const fn value(self) -> u32 {
        self.0
    }
}

/// Subset of `KeyCode` that contains only mouse buttons.
#[derive(Debug, EnumSetType)]
pub enum MouseButton {
    Unknown,
    Left,
    Right,
    Middle,
}

impl From<MouseButton> for KeyCode {
    fn from(button: MouseButton) -> Self {
        match button {
            MouseButton::Unknown => Self::UNKNOWN,
            MouseButton::Left => Self::MOUSE_LEFT,
            MouseButton::Right => Self::MOUSE_RIGHT,
            MouseButton::Middle => Self::MOUSE_MIDDLE,
        }
    }
}

/// Key codes for SWF4 keyPress button handlers.
///
/// These are annoyingly different than `Key.isDown` key codes.
///
/// TODO: After 18, these are mostly ASCII... should we just use u8? How are different
///   keyboard layouts/languages handled?
///   SWF19 pp. 198-199
#[derive(Debug, PartialEq, Eq, Copy, Clone, FromPrimitive, ToPrimitive)]
pub enum ButtonKeyCode {
    Unknown = 0,
    Left = 1,
    Right = 2,
    Home = 3,
    End = 4,
    Insert = 5,
    Delete = 6,
    Backspace = 8,
    Return = 13,
    Up = 14,
    Down = 15,
    PgUp = 16,
    PgDown = 17,
    Tab = 18,
    Escape = 19,
    Space = 32,
    Exclamation = 33,
    DoubleQuote = 34,
    NumberSign = 35,
    Dollar = 36,
    Percent = 37,
    Ampersand = 38,
    SingleQuote = 39,
    LParen = 40,
    RParen = 41,
    Asterisk = 42,
    Plus = 43,
    Comma = 44,
    Minus = 45,
    Period = 46,
    Slash = 47,
    Zero = 48,
    One = 49,
    Two = 50,
    Three = 51,
    Four = 52,
    Five = 53,
    Six = 54,
    Seven = 55,
    Eight = 56,
    Nine = 57,
    Colon = 58,
    Semicolon = 59,
    LessThan = 60,
    Equals = 61,
    GreaterThan = 62,
    Question = 63,
    At = 64,
    UppercaseA = 65,
    UppercaseB = 66,
    UppercaseC = 67,
    UppercaseD = 68,
    UppercaseE = 69,
    UppercaseF = 70,
    UppercaseG = 71,
    UppercaseH = 72,
    UppercaseI = 73,
    UppercaseJ = 74,
    UppercaseK = 75,
    UppercaseL = 76,
    UppercaseM = 77,
    UppercaseN = 78,
    UppercaseO = 79,
    UppercaseP = 80,
    UppercaseQ = 81,
    UppercaseR = 82,
    UppercaseS = 83,
    UppercaseT = 84,
    UppercaseU = 85,
    UppercaseV = 86,
    UppercaseW = 87,
    UppercaseX = 88,
    UppercaseY = 89,
    UppercaseZ = 90,
    LBracket = 91,
    Backslash = 92,
    RBracket = 93,
    Caret = 94,
    Underscore = 95,
    Backquote = 96,
    A = 97,
    B = 98,
    C = 99,
    D = 100,
    E = 101,
    F = 102,
    G = 103,
    H = 104,
    I = 105,
    J = 106,
    K = 107,
    L = 108,
    M = 109,
    N = 110,
    O = 111,
    P = 112,
    Q = 113,
    R = 114,
    S = 115,
    T = 116,
    U = 117,
    V = 118,
    W = 119,
    X = 120,
    Y = 121,
    Z = 122,
    LBrace = 123,
    Pipe = 124,
    RBrace = 125,
    Tilde = 126,
}

impl ButtonKeyCode {
    pub fn from_u8(n: u8) -> Option<Self> {
        num_traits::FromPrimitive::from_u8(n)
    }

    pub fn from_key_code(key_code: KeyCode) -> Option<Self> {
        Some(match key_code {
            KeyCode::LEFT => Self::Left,
            KeyCode::RIGHT => Self::Right,
            KeyCode::HOME => Self::Home,
            KeyCode::END => Self::End,
            KeyCode::INSERT => Self::Insert,
            KeyCode::DELETE => Self::Delete,
            KeyCode::BACKSPACE => Self::Backspace,
            KeyCode::ENTER => Self::Return,
            KeyCode::UP => Self::Up,
            KeyCode::DOWN => Self::Down,
            KeyCode::PAGE_UP => Self::PgUp,
            KeyCode::PAGE_DOWN => Self::PgDown,
            KeyCode::ESCAPE => Self::Escape,
            KeyCode::TAB => Self::Tab,
            _ => return None,
        })
    }

    pub fn from_input_event(event: &InputEvent) -> Option<Self> {
        match event {
            // ASCII characters convert directly to keyPress button events.
            InputEvent::TextInput { codepoint }
                if *codepoint as u32 >= 32 && *codepoint as u32 <= 126 =>
            {
                Some(Self::from_u8(*codepoint as u8).unwrap())
            }

            // Special keys have custom values for keyPress.
            InputEvent::KeyDown { key_code, .. } => Self::from_key_code(*key_code),
            _ => None,
        }
    }

    pub fn to_u8(&self) -> u8 {
        num_traits::ToPrimitive::to_u8(self).unwrap_or_default()
    }
}

#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[derive(Debug, PartialEq, Eq, Copy, Clone, Hash)]
pub enum GamepadButton {
    South,
    East,
    North,
    West,
    LeftTrigger,
    LeftTrigger2,
    RightTrigger,
    RightTrigger2,
    Select,
    Start,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
}

pub struct ParseEnumError;

impl FromStr for GamepadButton {
    type Err = ParseEnumError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "south" => Self::South,
            "east" => Self::East,
            "north" => Self::North,
            "west" => Self::West,
            "left-trigger" => Self::LeftTrigger,
            "left-trigger-2" => Self::LeftTrigger2,
            "right-trigger" => Self::RightTrigger,
            "right-trigger-2" => Self::RightTrigger2,
            "select" => Self::Select,
            "start" => Self::Start,
            "dpad-up" => Self::DPadUp,
            "dpad-down" => Self::DPadDown,
            "dpad-left" => Self::DPadLeft,
            "dpad-right" => Self::DPadRight,
            _ => return Err(ParseEnumError),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyDescriptor {
    pub physical_key: PhysicalKey,
    pub logical_key: LogicalKey,
    pub key_location: KeyLocation,
}

/// Physical keys are keys that exist physically on a keyboard (or other devices).
///
/// For instance:
/// * pressing <kbd>E</kbd> while using ANSI keyboard and Colemak keyboard layout
///   will produce physical key [`PhysicalKey::KeyE`] and logical key `F`,
/// * pressing left backslash on a UK keyboard will produce physical key
///   [`PhysicalKey::IntlBackslash`] and logical key `\`.
///
/// See <https://w3c.github.io/uievents-code/#code-value-tables>.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PhysicalKey {
    Unknown = 0,

    // Alphanumeric Section
    Backquote,
    Digit0,
    Digit1,
    Digit2,
    Digit4,
    Digit3,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    Minus,
    Equal,
    IntlYen,
    KeyA,
    KeyB,
    KeyC,
    KeyD,
    KeyE,
    KeyF,
    KeyG,
    KeyH,
    KeyI,
    KeyJ,
    KeyK,
    KeyL,
    KeyM,
    KeyN,
    KeyO,
    KeyP,
    KeyQ,
    KeyR,
    KeyS,
    KeyT,
    KeyU,
    KeyV,
    KeyW,
    KeyX,
    KeyY,
    KeyZ,
    BracketLeft,
    BracketRight,
    Backslash,
    Semicolon,
    Quote,
    IntlBackslash,
    Comma,
    Period,
    Slash,
    IntlRo,
    Backspace,
    Tab,
    CapsLock,
    Enter,
    ShiftLeft,
    ShiftRight,
    ControlLeft,
    SuperLeft,
    AltLeft,
    Space,
    AltRight,
    SuperRight,
    ContextMenu,
    ControlRight,

    // Control Pad Section
    Insert,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,

    // Arrow Pad Section
    ArrowUp,
    ArrowLeft,
    ArrowDown,
    ArrowRight,

    // Numpad Section
    NumLock,
    NumpadDivide,
    NumpadMultiply,
    NumpadSubtract,
    Numpad7,
    Numpad8,
    Numpad9,
    Numpad4,
    Numpad5,
    Numpad6,
    Numpad1,
    Numpad2,
    Numpad3,
    Numpad0,
    NumpadAdd,
    NumpadComma,
    NumpadEnter,
    NumpadDecimal,

    // Function Section
    Escape,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    F13,
    F14,
    F15,
    F16,
    F17,
    F18,
    F19,
    F20,
    F21,
    F22,
    F23,
    F24,
    F25,
    F26,
    F27,
    F28,
    F29,
    F30,
    F31,
    F32,
    F33,
    F34,
    F35,
    Fn,
    FnLock,
    PrintScreen,
    ScrollLock,
    Pause,
}

/// Logical key represents the semantics behind a pressed physical key
/// taking into account any system keyboard layouts and mappings.
///
/// Most keys will be mapped into a [`LogicalKey::Character`], but some keys that do not produce
/// any characters (such as `F1...Fn` keys, `Home`, `Ctrl`, etc.) will be mapped into
/// [`LogicalKey::Named`], which is similar to a physical key, but:
/// * it does not take into account duplicate keys, e.g. there's only one Shift,
/// * it respects the keyboard layout, so that e.g. pressing <kbd>CapsLock</kbd>
///   with Colemak can produce `Backspace`.
///
/// See <https://w3c.github.io/uievents-key/>.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LogicalKey {
    Unknown,
    Character(char),
    Named(NamedKey),
}

impl LogicalKey {
    pub fn character(self) -> Option<char> {
        match self {
            Self::Unknown => None,
            Self::Character(ch) => Some(ch),
            Self::Named(NamedKey::Backspace) => Some('\u{0008}'),
            Self::Named(NamedKey::Tab) => Some('\u{0009}'),
            Self::Named(NamedKey::Enter) => Some('\u{000D}'),
            Self::Named(NamedKey::Escape) => Some('\u{001B}'),
            Self::Named(NamedKey::Delete) => Some('\u{007F}'),
            Self::Named(_) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NamedKey {
    // Modifier Keys
    Alt,
    AltGraph,
    CapsLock,
    Control,
    Fn,
    FnLock,
    Super,
    NumLock,
    ScrollLock,
    Shift,
    Symbol,
    SymbolLock,

    // Whitespace Keys
    Enter,
    Tab,

    // Navigation Keys
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    End,
    Home,
    PageDown,
    PageUp,

    // Editing Keys
    Backspace,
    Clear,
    Copy,
    CrSel,
    Cut,
    Delete,
    EraseEof,
    ExSel,
    Insert,
    Paste,
    Redo,
    Undo,

    // UI Keys
    ContextMenu,
    Escape,
    Pause,
    Play,
    Select,
    ZoomIn,
    ZoomOut,

    // Device Keys
    PrintScreen,

    // General-Purpose Function Keys
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    F13,
    F14,
    F15,
    F16,
    F17,
    F18,
    F19,
    F20,
    F21,
    F22,
    F23,
    F24,
    F25,
    F26,
    F27,
    F28,
    F29,
    F30,
    F31,
    F32,
    F33,
    F34,
    F35,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyLocation {
    Standard = 0,
    Left = 1,
    Right = 2,
    Numpad = 3,
}

#[derive(Debug, Clone)]
pub enum PlayerNotification {
    ImeNotification(ImeNotification),
}

#[derive(Debug, Clone)]
pub enum ImeNotification {
    ImeReady {
        purpose: ImePurpose,
        cursor_area: ImeCursorArea,
    },
    ImePurposeUpdated(ImePurpose),
    ImeCursorAreaUpdated(ImeCursorArea),
    ImeNotReady,
}

#[derive(Debug, Clone)]
pub enum ImePurpose {
    Standard,
    Password,
}

#[derive(Debug, Clone)]
pub struct ImeCursorArea {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}
