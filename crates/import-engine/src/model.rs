//! Shared value enums used by more than one importer.

/// The kind of row a `daily_summary` record represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordType {
    Invoice,
    Return,
    Other,
    PaymentMethod,
}

impl RecordType {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Invoice => "INVOICE",
            Self::Return => "RETURN",
            Self::Other => "OTHER",
            Self::PaymentMethod => "PAYMENT_METHOD",
        }
    }
}

/// Payment methods exposed by `KiotViet` exports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaymentMethod {
    /// "All methods" for a document-level row.
    All,
    Cash,
    Card,
    Wallet,
    Transfer,
    Other,
}

impl PaymentMethod {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "ALL",
            Self::Cash => "CASH",
            Self::Card => "CARD",
            Self::Wallet => "WALLET",
            Self::Transfer => "TRANSFER",
            Self::Other => "OTHER",
        }
    }
}
