//! QVM v8 opcode enumeration and mnemonic names.

/// One assigned QVM v8 opcode byte in the range `0x00..=0x2f`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Opcode {
    /// `0x00` BRK terminates a top-level or argument block.
    Brk = 0x00,

    /// `0x01` NOP performs no operation.
    Nop = 0x01,

    /// `0x02` PUSH pushes a raw 32-bit immediate.
    Push = 0x02,

    /// `0x03` PUSHB pushes a signed 8-bit immediate.
    PushB = 0x03,

    /// `0x04` PUSHW pushes a signed 16-bit immediate.
    PushW = 0x04,

    /// `0x05` PUSHF pushes little-endian float32 bits.
    PushF = 0x05,

    /// `0x06` PUSHA pushes a raw 32-bit address-like value.
    PushA = 0x06,

    /// `0x07` PUSHS pushes an inline NUL-terminated string literal.
    PushS = 0x07,

    /// `0x08` PUSHSI indexes the string table with a 32-bit index.
    PushSi = 0x08,

    /// `0x09` PUSHSIB indexes the string table with an 8-bit index.
    PushSiB = 0x09,

    /// `0x0a` PUSHSIW indexes the string table with a 16-bit index.
    PushSiW = 0x0A,

    /// `0x0b` PUSHI pushes an inline NUL-terminated identifier.
    PushI = 0x0B,

    /// `0x0c` PUSHII indexes the identifier table with a 32-bit index.
    PushIi = 0x0C,

    /// `0x0d` PUSHIIB indexes the identifier table with an 8-bit index.
    PushIiB = 0x0D,

    /// `0x0e` PUSHIIW indexes the identifier table with a 16-bit index.
    PushIiW = 0x0E,

    /// `0x0f` PUSH0 pushes zero.
    PushZero = 0x0F,

    /// `0x10` PUSH1 pushes one.
    PushOne = 0x10,

    /// `0x11` PUSHM pushes minus one.
    PushM = 0x11,

    /// `0x12` POP discards a value.
    Pop = 0x12,

    /// `0x13` RET returns from a call-like block.
    Ret = 0x13,

    /// `0x14` BRA branches by a signed displacement relative to the next instruction.
    Bra = 0x14,

    /// `0x15` BF branches when the condition is false.
    Bf = 0x15,

    /// `0x16` BT branches when the condition is true.
    Bt = 0x16,

    /// `0x17` JSR branches to a subroutine target.
    Jsr = 0x17,

    /// `0x18` CALL invokes a native callback with evaluated argument blocks.
    Call = 0x18,

    /// `0x19` ADD adds two numbers.
    Add = 0x19,

    /// `0x1a` SUB subtracts two numbers.
    Sub = 0x1A,

    /// `0x1b` MUL multiplies two numbers.
    Mul = 0x1B,

    /// `0x1c` DIV divides two numbers.
    Div = 0x1C,

    /// `0x1d` SHL shifts left.
    Shl = 0x1D,

    /// `0x1e` SHR shifts right.
    Shr = 0x1E,

    /// `0x1f` AND computes bitwise and.
    And = 0x1F,

    /// `0x20` OR computes bitwise or.
    Or = 0x20,

    /// `0x21` XOR computes bitwise exclusive or.
    Xor = 0x21,

    /// `0x22` LAND computes logical and.
    Land = 0x22,

    /// `0x23` LOR computes logical or.
    Lor = 0x23,

    /// `0x24` EQ tests equality.
    Eq = 0x24,

    /// `0x25` NE tests inequality.
    Ne = 0x25,

    /// `0x26` LT tests less than.
    Lt = 0x26,

    /// `0x27` LE tests less than or equal.
    Le = 0x27,

    /// `0x28` GT tests greater than.
    Gt = 0x28,

    /// `0x29` GE tests greater than or equal.
    Ge = 0x29,

    /// `0x2a` ASSIGN writes a script variable.
    Assign = 0x2A,

    /// `0x2b` PLUS applies unary plus.
    Plus = 0x2B,

    /// `0x2c` MINUS negates a number.
    Minus = 0x2C,

    /// `0x2d` INV inverts a value.
    Inv = 0x2D,

    /// `0x2e` NOT applies logical negation.
    Not = 0x2E,

    /// `0x2f` BLK embeds a length-prefixed raw payload.
    Blk = 0x2F,
}

impl Opcode {
    /// Maps one opcode byte to its assigned enum variant.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0x00 => Some(Self::Brk),
            0x01 => Some(Self::Nop),
            0x02 => Some(Self::Push),
            0x03 => Some(Self::PushB),
            0x04 => Some(Self::PushW),
            0x05 => Some(Self::PushF),
            0x06 => Some(Self::PushA),
            0x07 => Some(Self::PushS),
            0x08 => Some(Self::PushSi),
            0x09 => Some(Self::PushSiB),
            0x0A => Some(Self::PushSiW),
            0x0B => Some(Self::PushI),
            0x0C => Some(Self::PushIi),
            0x0D => Some(Self::PushIiB),
            0x0E => Some(Self::PushIiW),
            0x0F => Some(Self::PushZero),
            0x10 => Some(Self::PushOne),
            0x11 => Some(Self::PushM),
            0x12 => Some(Self::Pop),
            0x13 => Some(Self::Ret),
            0x14 => Some(Self::Bra),
            0x15 => Some(Self::Bf),
            0x16 => Some(Self::Bt),
            0x17 => Some(Self::Jsr),
            0x18 => Some(Self::Call),
            0x19 => Some(Self::Add),
            0x1A => Some(Self::Sub),
            0x1B => Some(Self::Mul),
            0x1C => Some(Self::Div),
            0x1D => Some(Self::Shl),
            0x1E => Some(Self::Shr),
            0x1F => Some(Self::And),
            0x20 => Some(Self::Or),
            0x21 => Some(Self::Xor),
            0x22 => Some(Self::Land),
            0x23 => Some(Self::Lor),
            0x24 => Some(Self::Eq),
            0x25 => Some(Self::Ne),
            0x26 => Some(Self::Lt),
            0x27 => Some(Self::Le),
            0x28 => Some(Self::Gt),
            0x29 => Some(Self::Ge),
            0x2A => Some(Self::Assign),
            0x2B => Some(Self::Plus),
            0x2C => Some(Self::Minus),
            0x2D => Some(Self::Inv),
            0x2E => Some(Self::Not),
            0x2F => Some(Self::Blk),
            _ => None,
        }
    }

    /// Returns the assigned byte value for this opcode.
    #[must_use]
    pub const fn byte(self) -> u8 {
        self as u8
    }

    /// Returns the canonical uppercase mnemonic.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Brk => "BRK",
            Self::Nop => "NOP",
            Self::Push => "PUSH",
            Self::PushB => "PUSHB",
            Self::PushW => "PUSHW",
            Self::PushF => "PUSHF",
            Self::PushA => "PUSHA",
            Self::PushS => "PUSHS",
            Self::PushSi => "PUSHSI",
            Self::PushSiB => "PUSHSIB",
            Self::PushSiW => "PUSHSIW",
            Self::PushI => "PUSHI",
            Self::PushIi => "PUSHII",
            Self::PushIiB => "PUSHIIB",
            Self::PushIiW => "PUSHIIW",
            Self::PushZero => "PUSH0",
            Self::PushOne => "PUSH1",
            Self::PushM => "PUSHM",
            Self::Pop => "POP",
            Self::Ret => "RET",
            Self::Bra => "BRA",
            Self::Bf => "BF",
            Self::Bt => "BT",
            Self::Jsr => "JSR",
            Self::Call => "CALL",
            Self::Add => "ADD",
            Self::Sub => "SUB",
            Self::Mul => "MUL",
            Self::Div => "DIV",
            Self::Shl => "SHL",
            Self::Shr => "SHR",
            Self::And => "AND",
            Self::Or => "OR",
            Self::Xor => "XOR",
            Self::Land => "LAND",
            Self::Lor => "LOR",
            Self::Eq => "EQ",
            Self::Ne => "NE",
            Self::Lt => "LT",
            Self::Le => "LE",
            Self::Gt => "GT",
            Self::Ge => "GE",
            Self::Assign => "ASSIGN",
            Self::Plus => "PLUS",
            Self::Minus => "MINUS",
            Self::Inv => "INV",
            Self::Not => "NOT",
            Self::Blk => "BLK",
        }
    }
}
