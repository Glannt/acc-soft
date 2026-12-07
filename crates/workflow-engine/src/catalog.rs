//! The closed node catalog (WF-SPEC-001 §5, ADR-011).
//!
//! Every node a workflow may contain is listed here, with typed ports and
//! declared parameters. There is no node that runs code, calls the network
//! or evaluates free text: a workflow can only arrange what the app already
//! does. Adding a node means adding it here, with tests.

use serde::Serialize;
use serde_json::{Map, Value};

/// What travels on an edge (WF-SPEC-001 §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DataType {
    /// A workbook on disk with its SHA-256 and file type.
    SourceFile,
    ValidationReport,
    DailyReport,
    InvoiceDetail,
    ReturnDetail,
    /// Rows of a user-defined Excel file read through its schema (ADR-012).
    SourceTable,
    /// One row per key from a reconcile node (ADR-012 §2).
    ReconcileTable,
    Findings,
    /// Control only, carries no data.
    Signal,
}

impl DataType {
    /// Vietnamese name used in messages.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::SourceFile => "Tệp nguồn",
            Self::ValidationReport => "Kết quả kiểm tra tệp",
            Self::DailyReport => "Báo cáo cuối ngày",
            Self::InvoiceDetail => "Chi tiết hóa đơn",
            Self::ReturnDetail => "Trả hàng",
            Self::SourceTable => "Bảng từ tệp Excel",
            Self::ReconcileTable => "Bảng đối soát",
            Self::Findings => "Kết quả đối soát",
            Self::Signal => "Tín hiệu",
        }
    }
}

/// Whether a node can be used now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum NodeStatus {
    Available,
    /// Listed so workflows can be planned, refused until implemented.
    Reserved,
}

/// The kind of value a parameter takes. Values only, never expressions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ParamKind {
    /// One of a fixed list.
    Choice { options: &'static [&'static str] },
    /// A stored configuration version (`>= 1`); absent = the active one.
    Version,
    /// Free text up to `max` characters (a folder, a label).
    Text { max: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ParamSpec {
    pub name: &'static str,
    pub label: &'static str,
    pub kind: ParamKind,
    pub required: bool,
}

/// A port's data type: fixed, or chosen by the node's `file` parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "type", rename_all = "snake_case")]
pub enum PortType {
    Fixed(DataType),
    /// `daily_report` → `DailyReport`, `invoice_detail` → `InvoiceDetail`,
    /// `return_detail` → `ReturnDetail`.
    ByFile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PortSpec {
    pub name: &'static str,
    pub data: PortType,
    /// An input that must be connected for the node to run.
    pub required: bool,
    /// An input that accepts several edges (collecting findings).
    pub many: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct NodeSpec {
    /// Stable type code, e.g. `rule.bc_reconcile`.
    pub kind: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub status: NodeStatus,
    pub inputs: &'static [PortSpec],
    pub outputs: &'static [PortSpec],
    pub params: &'static [ParamSpec],
}

impl NodeSpec {
    #[must_use]
    pub fn is_trigger(&self) -> bool {
        self.kind.starts_with("trigger.")
    }

    #[must_use]
    pub fn is_rule(&self) -> bool {
        self.kind.starts_with("rule.")
    }

    #[must_use]
    pub fn is_store(&self) -> bool {
        self.kind == "output.store_run"
    }

    #[must_use]
    pub fn input(&self, name: &str) -> Option<&PortSpec> {
        self.inputs.iter().find(|port| port.name == name)
    }

    #[must_use]
    pub fn output(&self, name: &str) -> Option<&PortSpec> {
        self.outputs.iter().find(|port| port.name == name)
    }
}

/// Values of the `file` parameter.
pub const FILE_KINDS: &[&str] = &["daily_report", "invoice_detail", "return_detail"];

/// Resolves a port type with the node's parameters; `None` when `ByFile`
/// and the `file` parameter is missing or invalid (reported elsewhere).
#[must_use]
pub fn resolve(port: &PortType, params: &Map<String, Value>) -> Option<DataType> {
    match port {
        PortType::Fixed(data) => Some(*data),
        PortType::ByFile => match params.get("file").and_then(Value::as_str)? {
            "daily_report" => Some(DataType::DailyReport),
            "invoice_detail" => Some(DataType::InvoiceDetail),
            "return_detail" => Some(DataType::ReturnDetail),
            _ => None,
        },
    }
}

const fn input(name: &'static str, data: DataType) -> PortSpec {
    PortSpec {
        name,
        data: PortType::Fixed(data),
        required: true,
        many: false,
    }
}

/// An input a node may leave unconnected (see the one-of rule in `validate`).
const fn optional_input(name: &'static str, data: DataType) -> PortSpec {
    PortSpec {
        name,
        data: PortType::Fixed(data),
        required: false,
        many: false,
    }
}

const fn output(name: &'static str, data: DataType) -> PortSpec {
    PortSpec {
        name,
        data: PortType::Fixed(data),
        required: false,
        many: false,
    }
}

const fn version(name: &'static str, label: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label,
        kind: ParamKind::Version,
        required: false,
    }
}

const START: &[PortSpec] = &[output("start", DataType::Signal)];
const NEEDS_START: &[PortSpec] = &[input("start", DataType::Signal)];
const FINDINGS_OUT: &[PortSpec] = &[output("findings", DataType::Findings)];
/// Every node, in display order.
pub const CATALOG: &[NodeSpec] = &[
    // --- Triggers (WF-Q3: manual and folder only) -------------------------
    NodeSpec {
        kind: "trigger.manual",
        label: "Bấm chạy",
        description: "Người dùng bấm “Chạy đối soát” và chọn ngày bán.",
        status: NodeStatus::Available,
        inputs: &[],
        outputs: START,
        params: &[],
    },
    // --- Sources -----------------------------------------------------------
    NodeSpec {
        kind: "source.excel",
        label: "Tệp Excel",
        description: "Tệp Excel bạn tự khai báo cột (CR-002). Đọc theo khai báo đã lưu; nối vào bước Đối soát.",
        status: NodeStatus::Available,
        inputs: NEEDS_START,
        outputs: &[output("table", DataType::SourceTable)],
        params: &[
            ParamSpec {
                name: "schema",
                label: "Khai báo cột",
                kind: ParamKind::Text { max: 64 },
                required: true,
            },
            version("schema_version", "Phiên bản khai báo cột"),
        ],
    },
    // --- Import ------------------------------------------------------------
    // --- Reconcile (CR-002, ADR-012 §2) -------------------------------------
    NodeSpec {
        kind: "reconcile.tables",
        label: "Đối soát",
        description: "Ghép hai Tệp Excel theo cột khóa, so các cột tiền theo cấu hình bạn tạo; ra bảng đối soát mỗi mã một dòng. Cổng Kết quả (tùy chọn): các đơn chỉ có ở một tệp, khi cấu hình bật báo.",
        status: NodeStatus::Available,
        inputs: &[
            input("left", DataType::SourceTable),
            input("right", DataType::SourceTable),
        ],
        // WF-104: `findings` is optional; old workflows leave it unconnected.
        outputs: &[
            output("table", DataType::ReconcileTable),
            output("findings", DataType::Findings),
        ],
        params: &[
            ParamSpec {
                name: "set",
                label: "Cấu hình đối soát",
                kind: ParamKind::Text { max: 64 },
                required: true,
            },
            version("set_version", "Phiên bản cấu hình đối soát"),
        ],
    },
    // --- Check (CR-002, ADR-012 §3) -----------------------------------------
    NodeSpec {
        kind: "check.criteria",
        label: "Kiểm tra",
        description: "Kiểm tra từng dòng hoặc từng nhóm của một Tệp Excel, hoặc đọc bảng đối soát (chỉ đọc), theo tiêu chí bạn tạo. Nối đúng một cổng vào.",
        status: NodeStatus::Available,
        inputs: &[
            optional_input("table", DataType::SourceTable),
            optional_input("reconcile", DataType::ReconcileTable),
        ],
        outputs: FINDINGS_OUT,
        params: &[
            ParamSpec {
                name: "criteria",
                label: "Bộ tiêu chí",
                kind: ParamKind::Text { max: 64 },
                required: true,
            },
            version("criteria_version", "Phiên bản bộ tiêu chí"),
        ],
    },
    // --- Rules (the four steps) -------------------------------------------
    // --- Flow ----------------------------------------------------------------
    NodeSpec {
        kind: "flow.merge_findings",
        label: "Gộp kết quả",
        description: "Gộp kết quả của nhiều bước, giữ nguyên từng kết quả.",
        status: NodeStatus::Available,
        inputs: &[PortSpec {
            name: "findings",
            data: PortType::Fixed(DataType::Findings),
            required: true,
            many: true,
        }],
        outputs: FINDINGS_OUT,
        params: &[],
    },
    // --- Output --------------------------------------------------------------
    NodeSpec {
        kind: "output.store_run",
        label: "Lưu lần đối soát",
        description: "Lưu kết quả để xem, xác minh và mở lại (bắt buộc cho mọi kết quả quy tắc).",
        status: NodeStatus::Available,
        inputs: &[input("findings", DataType::Findings)],
        outputs: FINDINGS_OUT,
        params: &[],
    },
];

/// The spec of a node type, if it is in the catalog.
#[must_use]
pub fn spec(kind: &str) -> Option<&'static NodeSpec> {
    CATALOG.iter().find(|spec| spec.kind == kind)
}
