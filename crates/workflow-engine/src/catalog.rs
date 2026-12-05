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

const fn by_file(name: &'static str, required: bool) -> PortSpec {
    PortSpec {
        name,
        data: PortType::ByFile,
        required,
        many: false,
    }
}

const FILE_PARAM: ParamSpec = ParamSpec {
    name: "file",
    label: "Loại tệp",
    kind: ParamKind::Choice {
        options: FILE_KINDS,
    },
    required: true,
};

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
const FILE_OUT: &[PortSpec] = &[output("file", DataType::SourceFile)];
const FINDINGS_OUT: &[PortSpec] = &[output("findings", DataType::Findings)];
const INVOICES_IN: &[PortSpec] = &[input("invoices", DataType::InvoiceDetail)];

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
    NodeSpec {
        kind: "trigger.folder",
        label: "Theo thư mục",
        description: "Tự chạy khi thư mục đã chọn có đủ các tệp của cùng một ngày; mỗi bộ tệp chỉ chạy một lần.",
        status: NodeStatus::Available,
        inputs: &[],
        outputs: START,
        params: &[ParamSpec {
            name: "folder",
            label: "Thư mục",
            kind: ParamKind::Text { max: 260 },
            required: true,
        }],
    },
    // --- Sources -----------------------------------------------------------
    NodeSpec {
        kind: "source.daily_report",
        label: "Tệp báo cáo cuối ngày ({BC})",
        description: "Tệp báo cáo cuối ngày ({BC}) được chọn hoặc tìm thấy trong thư mục.",
        status: NodeStatus::Available,
        inputs: NEEDS_START,
        outputs: FILE_OUT,
        params: &[],
    },
    NodeSpec {
        kind: "source.invoice_detail",
        label: "Tệp hóa đơn chi tiết ({HDCT})",
        description: "Tệp hóa đơn chi tiết ({HDCT}) được chọn hoặc tìm thấy trong thư mục.",
        status: NodeStatus::Available,
        inputs: NEEDS_START,
        outputs: FILE_OUT,
        params: &[],
    },
    NodeSpec {
        kind: "source.return_detail",
        label: "Tệp hóa đơn trả hàng ({HDTH})",
        description: "Danh sách chi tiết trả hàng ({HDTH}) xuất từ KiotViet, mỗi dòng một sản phẩm trả.",
        status: NodeStatus::Reserved,
        inputs: NEEDS_START,
        outputs: FILE_OUT,
        params: &[],
    },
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
    NodeSpec {
        kind: "source.ledger",
        label: "Dữ liệu đã nhập",
        description: "Dùng dữ liệu đã có trong sổ cho ngày bán thay vì nhập lại tệp.",
        status: NodeStatus::Available,
        inputs: NEEDS_START,
        outputs: &[by_file("data", false)],
        params: &[FILE_PARAM],
    },
    // --- Import ------------------------------------------------------------
    NodeSpec {
        kind: "import.validate",
        label: "Kiểm tra tệp",
        description: "Kiểm tra tiêu đề cột, kiểu dữ liệu và ngày trong tệp. Có lỗi thì dừng nhánh này.",
        status: NodeStatus::Available,
        inputs: &[input("file", DataType::SourceFile)],
        outputs: &[
            output("file", DataType::SourceFile),
            output("report", DataType::ValidationReport),
        ],
        params: &[FILE_PARAM],
    },
    NodeSpec {
        kind: "import.duplicate_check",
        label: "Chống nhập trùng",
        description: "Không nhận lại tệp đã nhập (cùng nội dung) hoặc hóa đơn đã có trong sổ.",
        status: NodeStatus::Available,
        inputs: &[input("file", DataType::SourceFile)],
        outputs: &[
            output("file", DataType::SourceFile),
            output("report", DataType::ValidationReport),
        ],
        params: &[FILE_PARAM],
    },
    NodeSpec {
        kind: "import.map_columns",
        label: "Đọc cột theo cấu hình",
        description: "Đọc tệp theo cấu hình cột đang dùng; mỗi lần đổi cấu hình là một phiên bản mới.",
        status: NodeStatus::Available,
        inputs: &[input("file", DataType::SourceFile)],
        outputs: &[by_file("data", false)],
        params: &[
            FILE_PARAM,
            version("profile_version", "Phiên bản cấu hình cột"),
        ],
    },
    NodeSpec {
        kind: "import.persist",
        label: "Ghi vào sổ",
        description: "Ghi dữ liệu đã đọc vào sổ cục bộ, kèm phiên bản cấu hình đã dùng.",
        status: NodeStatus::Available,
        inputs: &[by_file("data", true)],
        outputs: &[by_file("data", false)],
        params: &[FILE_PARAM],
    },
    // --- Reconcile (CR-002, ADR-012 §2) -------------------------------------
    NodeSpec {
        kind: "reconcile.tables",
        label: "Đối soát",
        description: "Ghép hai Tệp Excel theo cột khóa, so các cột tiền theo cấu hình bạn tạo; ra bảng đối soát mỗi mã một dòng.",
        status: NodeStatus::Available,
        inputs: &[
            input("left", DataType::SourceTable),
            input("right", DataType::SourceTable),
        ],
        outputs: &[output("table", DataType::ReconcileTable)],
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
    NodeSpec {
        kind: "rule.dg06_sale_line_discount",
        label: "Bước 1 · SALE không giảm giá",
        description: "Sản phẩm có từ khóa SALE thì không được giảm giá thêm trên dòng.",
        status: NodeStatus::Available,
        inputs: INVOICES_IN,
        outputs: FINDINGS_OUT,
        params: &[version("keyword_version", "Phiên bản từ khóa SALE")],
    },
    NodeSpec {
        kind: "rule.dg01_stacked_discount",
        label: "Bước 1 · Không giảm hai lần",
        description: "Mỗi hóa đơn chỉ được giảm ở dòng sản phẩm hoặc ở tổng hóa đơn, không cả hai.",
        status: NodeStatus::Available,
        inputs: INVOICES_IN,
        outputs: FINDINGS_OUT,
        params: &[],
    },
    NodeSpec {
        kind: "rule.bc_reconcile",
        label: "Bước 2 · {HDCT} ↔ {BC}",
        description: "Ghép hóa đơn chi tiết ({HDCT}) với báo cáo cuối ngày ({BC}) theo mã hóa đơn, rồi so các khoản tiền theo cấu hình đối soát.",
        status: NodeStatus::Available,
        inputs: &[
            input("daily", DataType::DailyReport),
            input("invoices", DataType::InvoiceDetail),
        ],
        outputs: FINDINGS_OUT,
        params: &[version("profile_version", "Phiên bản quy tắc so sánh")],
    },
    NodeSpec {
        kind: "rule.return_reconcile",
        label: "Bước 3 · {HDTH} ↔ {BC}",
        description: "So hóa đơn trả hàng ({HDTH}) với báo cáo cuối ngày ({BC}): mã phiếu trả, khách hàng, tiền hàng trả, tiền trả khách.",
        status: NodeStatus::Reserved,
        inputs: &[
            input("daily", DataType::DailyReport),
            input("returns", DataType::ReturnDetail),
        ],
        outputs: FINDINGS_OUT,
        params: &[version("profile_version", "Phiên bản quy tắc so sánh")],
    },
    NodeSpec {
        kind: "rule.return_pairing",
        label: "Bước 4 · Ghép đơn trả với đơn bán",
        description: "Trong báo cáo cuối ngày ({BC}), ghép mỗi đơn trả với một đơn bán cùng khách, cùng nhân viên, tiền cộng lại bằng 0.",
        status: NodeStatus::Available,
        inputs: &[input("daily", DataType::DailyReport)],
        outputs: FINDINGS_OUT,
        params: &[version("profile_version", "Phiên bản quy tắc so sánh")],
    },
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
    NodeSpec {
        kind: "flow.if_findings",
        label: "Rẽ nhánh theo kết quả",
        description: "Có kết quả ở mức đã chọn trở lên thì đi nhánh “có”, không thì nhánh “không”.",
        status: NodeStatus::Available,
        inputs: &[input("findings", DataType::Findings)],
        outputs: &[
            output("findings", DataType::Findings),
            output("yes", DataType::Signal),
            output("no", DataType::Signal),
        ],
        params: &[ParamSpec {
            name: "min_severity",
            label: "Từ mức",
            kind: ParamKind::Choice {
                options: &["ERROR", "WARNING", "INFO"],
            },
            required: false,
        }],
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
    NodeSpec {
        kind: "output.export_excel",
        label: "Xuất Excel",
        description: "Xuất kết quả ra tệp Excel vào thư mục kết quả đã chọn. Chức năng này chưa có trong bản hiện tại.",
        status: NodeStatus::Reserved,
        inputs: &[
            input("findings", DataType::Findings),
            PortSpec {
                name: "when",
                data: PortType::Fixed(DataType::Signal),
                required: false,
                many: false,
            },
        ],
        outputs: &[],
        params: &[ParamSpec {
            name: "folder",
            label: "Thư mục kết quả",
            kind: ParamKind::Text { max: 260 },
            required: true,
        }],
    },
    NodeSpec {
        kind: "output.notify_local",
        label: "Thông báo trong app",
        description: "Hiện thông báo trong ứng dụng; không gửi ra ngoài.",
        status: NodeStatus::Reserved,
        inputs: &[input("findings", DataType::Findings)],
        outputs: &[],
        params: &[],
    },
];

/// The spec of a node type, if it is in the catalog.
#[must_use]
pub fn spec(kind: &str) -> Option<&'static NodeSpec> {
    CATALOG.iter().find(|spec| spec.kind == kind)
}
