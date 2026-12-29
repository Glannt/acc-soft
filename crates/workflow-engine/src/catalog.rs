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
    /// The files of a folder, read and not yet combined (CR-046): only
    /// `table.combine` takes them.
    SourceFiles,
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
            Self::SourceFiles => "Danh sách tệp",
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
    /// CR-023: kept so versions saved with it still open and run; not
    /// offered for new steps.
    Legacy,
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
    /// CR-042: a fill colour, `#RRGGBB`; absent = `default`.
    Color { default: &'static str },
    /// CR-023: a list of 1..=`max_items` non-empty texts of at most
    /// `max_chars` characters each (column keys, values to keep).
    List { max_items: usize, max_chars: usize },
    /// CR-034 "Tính tổng": 1..=`max_items` totals, each
    /// `{ "id", "name", "columns": [{ "side": "left"|"right", "column" }] }`
    /// with 1..=`max_columns` columns; texts of at most `max_chars`.
    Totals {
        max_items: usize,
        max_columns: usize,
        max_chars: usize,
    },
    /// CR-044 §5.1: 1..=`max_items` classes `{ "id", "name" }`, each an
    /// output of the step (see [`outputs_of`]); names of at most `max_chars`.
    Classes { max_items: usize, max_chars: usize },
    /// CR-046 §3.5 "Tách thành cột": `{ "column", "values": [{ "id", "value" }],
    /// "how": "sum"|"count", "measure"? }` with 1..=`max_items` values; the
    /// measure is given for a sum and only then.
    Split { max_items: usize, max_chars: usize },
    /// CR-044 §4 "Ghép bảng": `{ "id", "name", "keys": [{ "left", "right" }],
    /// "conditions"?: [{ "left", "op", "right" }], "time"?: { "left", "right",
    /// "before_minutes"?, "after_minutes"? }, "columns": [{ "side", "column",
    /// "key", "name" }] }`; texts of at most `max_chars`.
    Link {
        max_keys: usize,
        max_conditions: usize,
        max_columns: usize,
        max_minutes: u32,
        max_chars: usize,
    },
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
    /// Set when the data type does not tell the outputs of a step apart.
    pub label: Option<&'static str>,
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
    /// When to use the step, in one or two short sentences.
    pub description: &'static str,
    /// CR-046 §6: what an Excel user knows it as.
    pub excel: Option<&'static str>,
    /// CR-046 §7: the step's section on the guide page (an HTML id).
    pub guide: &'static str,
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
    pub fn input(&self, name: &str) -> Option<&PortSpec> {
        self.inputs.iter().find(|port| port.name == name)
    }
}

/// One output of a step, as its parameters make it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub name: String,
    pub label: Option<String>,
    /// `None` when not decided yet (see [`resolve`]).
    pub data: Option<DataType>,
}

/// The outputs of a step: one per class of its [`ParamKind::Classes`]
/// parameter, in the user's order, then the fixed ones. The port of a class
/// is `class:<id>`, so renaming or reordering classes keeps their wires and
/// no class can take the name of a fixed port. A malformed class has no
/// port; the validator reports it.
#[must_use]
pub fn outputs_of(spec: &NodeSpec, params: &Map<String, Value>) -> Vec<Output> {
    let classes = spec
        .params
        .iter()
        .find(|param| matches!(param.kind, ParamKind::Classes { .. }))
        .and_then(|param| params.get(param.name)?.as_array())
        .into_iter()
        .flatten()
        .filter_map(|class| {
            Some(Output {
                name: format!("class:{}", class.get("id")?.as_str()?),
                label: Some(class.get("name")?.as_str()?.to_string()),
                data: Some(DataType::SourceTable),
            })
        });
    let fixed = spec.outputs.iter().map(|port| Output {
        name: port.name.to_string(),
        label: port.label.map(str::to_string),
        data: resolve(&port.data, params),
    });
    classes.chain(fixed).collect()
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
        label: None,
        data: PortType::Fixed(data),
        required: true,
        many: false,
    }
}

/// An input a node may leave unconnected (see the one-of rule in `validate`).
const fn optional_input(name: &'static str, data: DataType) -> PortSpec {
    PortSpec {
        name,
        label: None,
        data: PortType::Fixed(data),
        required: false,
        many: false,
    }
}

const fn output(name: &'static str, data: DataType) -> PortSpec {
    PortSpec {
        name,
        label: None,
        data: PortType::Fixed(data),
        required: false,
        many: false,
    }
}

const fn labelled(name: &'static str, label: &'static str, data: DataType) -> PortSpec {
    PortSpec {
        label: Some(label),
        ..output(name, data)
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

/// CR-038: which table of a file with several tables an input reads; blank =
/// its first table.
const fn table_param(name: &'static str, label: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label,
        kind: ParamKind::Text { max: 40 },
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
        label: "Bắt đầu",
        description: "Quy trình chạy từ đây khi bạn bấm Chạy.",
        excel: None,
        guide: "bat-dau",
        status: NodeStatus::Available,
        inputs: &[],
        outputs: START,
        params: &[],
    },
    // --- Sources -----------------------------------------------------------
    NodeSpec {
        kind: "source.excel",
        label: "Lấy một tệp Excel",
        description: "Khi dữ liệu nằm trong một tệp. Bạn khai báo cột một lần, mỗi lần chạy chọn tệp.",
        excel: Some("Get Data › From Workbook"),
        guide: "lay-mot-tep-excel",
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
        kind: "source.files",
        label: "Lấy cả thư mục",
        description: "Khi dữ liệu nằm trong nhiều tệp cùng mẫu cột. Tên tệp đặt thế nào cũng được, ngày lấy từ dữ liệu.",
        excel: Some("Get Data › From Folder"),
        guide: "lay-ca-thu-muc",
        status: NodeStatus::Available,
        inputs: NEEDS_START,
        outputs: &[output("files", DataType::SourceFiles)],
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
        kind: "table.combine",
        label: "Gộp các tệp",
        description: "Nối các tệp của Lấy cả thư mục thành một bảng. Đơn có ở nhiều tệp chỉ giữ một.",
        excel: Some("Combine Files"),
        guide: "gop-cac-tep",
        status: NodeStatus::Available,
        inputs: &[input("files", DataType::SourceFiles)],
        outputs: &[
            labelled("table", "Bảng đã gộp", DataType::SourceTable),
            labelled("duplicates", "Đơn trùng", DataType::SourceTable),
        ],
        // Neither is given for an end-of-day report: they are fixed there.
        params: &[
            ParamSpec {
                name: "date_column",
                label: "Cột ngày",
                kind: ParamKind::Text { max: 64 },
                required: false,
            },
            ParamSpec {
                name: "duplicate_key",
                label: "Nhận ra đơn trùng theo",
                kind: ParamKind::List {
                    max_items: 3,
                    max_chars: 64,
                },
                required: false,
            },
        ],
    },
    NodeSpec {
        kind: "source.folder",
        label: "Thư mục Excel",
        description: "Khi có nhiều tệp cùng mẫu cột và tên tệp có ngày. Chạy riêng từng ngày hoặc gộp thành một bảng.",
        excel: Some("Get Data › From Folder"),
        guide: "thu-muc-excel",
        status: NodeStatus::Available,
        inputs: NEEDS_START,
        // LNK-003: `findings` has something only when the days are merged.
        outputs: &[
            output("table", DataType::SourceTable),
            output("findings", DataType::Findings),
        ],
        params: &[
            ParamSpec {
                name: "schema",
                label: "Khai báo cột",
                kind: ParamKind::Text { max: 64 },
                required: true,
            },
            version("schema_version", "Phiên bản khai báo cột"),
            // Absent = "each_day", as before LNK-003.
            ParamSpec {
                name: "mode",
                label: "Cách chạy",
                kind: ParamKind::Choice {
                    options: &["each_day", "merged"],
                },
                required: false,
            },
            ParamSpec {
                name: "code_column",
                label: "Cột mã đơn",
                kind: ParamKind::Text { max: 64 },
                required: false,
            },
        ],
    },
    // --- Import ------------------------------------------------------------
    // --- Reconcile (CR-002, ADR-012 §2) -------------------------------------
    NodeSpec {
        kind: "reconcile.tables",
        label: "Đối soát hai bảng",
        description: "Khi cần so hai bảng theo mã, ví dụ hóa đơn với báo cáo. Ra mỗi mã một dòng, kèm chênh lệch.",
        excel: Some("so hai sheet theo mã"),
        guide: "doi-soat-hai-bang",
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
            table_param("left_table", "Bảng trái"),
            table_param("right_table", "Bảng phải"),
        ],
    },
    // --- Check (CR-002, ADR-012 §3) -----------------------------------------
    NodeSpec {
        kind: "check.criteria",
        label: "Kiểm tra điều kiện",
        description: "Khi cần tìm dòng không đúng quy tắc bạn đặt. Đọc một bảng hoặc một bảng đối soát.",
        excel: Some("IF, tô màu có điều kiện"),
        guide: "kiem-tra-dieu-kien",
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
            table_param("table", "Bảng"),
            // CR-044 §5.2: both present = lines are judged in groups.
            ParamSpec {
                name: "group_column",
                label: "Cột nhóm",
                kind: ParamKind::Text { max: 64 },
                required: false,
            },
            ParamSpec {
                name: "group_pass",
                label: "Nhóm đạt khi",
                kind: ParamKind::Choice {
                    options: &["all", "any"],
                },
                required: false,
            },
        ],
    },
    // --- Rules (the four steps) -------------------------------------------
    // --- Table (CR-023 §3.3) -------------------------------------------------
    NodeSpec {
        kind: "table.filter",
        label: "Lọc dòng, chọn cột",
        description: "Khi chỉ cần một số dòng hoặc một số cột. Không đổi giá trị.",
        excel: Some("Filter (Lọc), ẩn cột"),
        guide: "loc-dong-chon-cot",
        status: NodeStatus::Available,
        inputs: &[input("table", DataType::SourceTable)],
        outputs: &[output("table", DataType::SourceTable)],
        params: &[
            ParamSpec {
                name: "columns",
                label: "Cột giữ lại",
                kind: ParamKind::List {
                    max_items: 200,
                    max_chars: 64,
                },
                required: true,
            },
            ParamSpec {
                name: "row_column",
                label: "Lọc dòng theo cột",
                kind: ParamKind::Text { max: 64 },
                required: false,
            },
            ParamSpec {
                name: "row_values",
                label: "Giữ dòng có giá trị",
                kind: ParamKind::List {
                    max_items: 50,
                    max_chars: 200,
                },
                required: false,
            },
            // The days themselves are picked for each run, not kept here.
            ParamSpec {
                name: "range_column",
                label: "Lọc theo khoảng ngày",
                kind: ParamKind::Text { max: 64 },
                required: false,
            },
            table_param("table", "Bảng"),
        ],
    },
    // --- Group (CR-027) ------------------------------------------------------
    NodeSpec {
        kind: "table.group",
        label: "Gom dòng",
        description: "Khi muốn nhiều dòng thành một, ví dụ các dòng hàng thành một dòng mỗi đơn.",
        excel: Some("Group By, PivotTable"),
        guide: "gom-dong",
        status: NodeStatus::Available,
        inputs: &[input("table", DataType::SourceTable)],
        outputs: &[output("table", DataType::SourceTable)],
        params: &[
            ParamSpec {
                name: "group_by",
                label: "Nhóm theo",
                kind: ParamKind::List {
                    max_items: 5,
                    max_chars: 64,
                },
                required: true,
            },
            ParamSpec {
                name: "once",
                label: "Lấy 1 lần",
                kind: ParamKind::List {
                    max_items: 200,
                    max_chars: 64,
                },
                required: false,
            },
            ParamSpec {
                name: "sum",
                label: "Cộng dồn",
                kind: ParamKind::List {
                    max_items: 200,
                    max_chars: 64,
                },
                required: false,
            },
            ParamSpec {
                name: "join",
                label: "Gộp chữ",
                kind: ParamKind::List {
                    max_items: 200,
                    max_chars: 64,
                },
                required: false,
            },
            ParamSpec {
                name: "min",
                label: "Nhỏ nhất",
                kind: ParamKind::List {
                    max_items: 200,
                    max_chars: 64,
                },
                required: false,
            },
            ParamSpec {
                name: "max",
                label: "Lớn nhất",
                kind: ParamKind::List {
                    max_items: 200,
                    max_chars: 64,
                },
                required: false,
            },
            ParamSpec {
                name: "by_day",
                label: "Gom theo ngày",
                kind: ParamKind::List {
                    max_items: 5,
                    max_chars: 64,
                },
                required: false,
            },
            ParamSpec {
                name: "by_month",
                label: "Gom theo tháng",
                kind: ParamKind::List {
                    max_items: 5,
                    max_chars: 64,
                },
                required: false,
            },
            ParamSpec {
                name: "count",
                label: "Đếm số dòng",
                kind: ParamKind::Choice {
                    options: &["lines"],
                },
                required: false,
            },
            ParamSpec {
                name: "split",
                label: "Tách thành cột",
                kind: ParamKind::Split {
                    max_items: 12,
                    max_chars: 80,
                },
                required: false,
            },
            table_param("table", "Bảng"),
        ],
    },
    // --- Totals (CR-034) -----------------------------------------------------
    NodeSpec {
        kind: "table.totals",
        label: "Tính tổng",
        description: "Khi cần tổng của cả bảng để so sánh. Ra một dòng; có ô trống thì tổng đó chưa có giá trị.",
        excel: Some("SUM"),
        guide: "tinh-tong",
        status: NodeStatus::Available,
        inputs: &[
            input("left", DataType::SourceTable),
            optional_input("right", DataType::SourceTable),
        ],
        outputs: &[output("table", DataType::SourceTable)],
        params: &[
            ParamSpec {
                name: "totals",
                label: "Các tổng",
                kind: ParamKind::Totals {
                    max_items: 50,
                    max_columns: 20,
                    max_chars: 80,
                },
                required: true,
            },
            table_param("left_table", "Bảng trái"),
            table_param("right_table", "Bảng phải"),
        ],
    },
    // --- Link (CR-044 §4) ----------------------------------------------------
    NodeSpec {
        kind: "table.link",
        label: "Dò và ghép bảng",
        description: "Khi cần tìm dòng tương ứng ở bảng khác. Lấy mọi dòng khớp; dòng không khớp vẫn giữ.",
        excel: Some("VLOOKUP, nhưng lấy mọi dòng khớp"),
        guide: "do-va-ghep-bang",
        status: NodeStatus::Available,
        inputs: &[
            input("left", DataType::SourceTable),
            input("right", DataType::SourceTable),
        ],
        outputs: &[output("table", DataType::SourceTable)],
        params: &[
            ParamSpec {
                name: "link",
                label: "Cách ghép",
                kind: ParamKind::Link {
                    max_keys: 5,
                    max_conditions: 5,
                    max_columns: 100,
                    // 366 days.
                    max_minutes: 527_040,
                    max_chars: 80,
                },
                required: true,
            },
            table_param("left_table", "Bảng trái"),
            table_param("right_table", "Bảng phải"),
        ],
    },
    // --- Classify (CR-044 §5) ------------------------------------------------
    NodeSpec {
        kind: "table.classify",
        label: "Phân loại",
        description: "Khi cần chia dòng thành từng loại bạn đặt. Mỗi loại một nhánh ra.",
        excel: Some("IF nhiều nhánh"),
        guide: "phan-loai",
        status: NodeStatus::Available,
        inputs: &[input("table", DataType::SourceTable)],
        outputs: &[
            labelled("unclassified", "Chưa phân loại", DataType::SourceTable),
            labelled("insufficient", "Chưa đủ dữ liệu", DataType::SourceTable),
            labelled("all", "Tất cả", DataType::SourceTable),
        ],
        params: &[
            ParamSpec {
                name: "classification",
                label: "Điều kiện phân loại",
                kind: ParamKind::Text { max: 64 },
                required: true,
            },
            version("classification_version", "Phiên bản điều kiện phân loại"),
            ParamSpec {
                name: "classes",
                label: "Các loại",
                kind: ParamKind::Classes {
                    max_items: 12,
                    max_chars: 80,
                },
                required: true,
            },
            // The key stays when the user renames the column, so later steps
            // keep reading it.
            ParamSpec {
                name: "column",
                label: "Mã cột kết quả",
                kind: ParamKind::Text { max: 40 },
                required: true,
            },
            ParamSpec {
                name: "column_name",
                label: "Tên cột kết quả",
                kind: ParamKind::Text { max: 80 },
                required: true,
            },
            table_param("table", "Bảng"),
        ],
    },
    // --- Flow ----------------------------------------------------------------
    NodeSpec {
        kind: "flow.merge_findings",
        label: "Gộp kết quả",
        description: "Gộp kết quả của nhiều bước, giữ nguyên từng kết quả.",
        excel: None,
        guide: "buoc-cu",
        status: NodeStatus::Legacy,
        inputs: &[PortSpec {
            name: "findings",
            label: None,
            data: PortType::Fixed(DataType::Findings),
            required: true,
            many: true,
        }],
        outputs: FINDINGS_OUT,
        params: &[],
    },
    // --- Output --------------------------------------------------------------
    NodeSpec {
        kind: "output.excel",
        label: "Xuất Excel",
        description: "Khi cần gửi hoặc lưu kết quả. Ghi tệp mới, tô màu dòng; không sửa tệp đã nạp.",
        excel: Some("Save As"),
        guide: "xuat-excel",
        status: NodeStatus::Available,
        inputs: &[PortSpec {
            name: "findings",
            label: None,
            data: PortType::Fixed(DataType::Findings),
            required: true,
            many: true,
        }],
        outputs: &[],
        params: &[
            ParamSpec {
                name: "mode",
                label: "Kiểu tệp",
                kind: ParamKind::Choice {
                    options: &["report", "copy"],
                },
                required: false,
            },
            ParamSpec {
                name: "name",
                label: "Tên tệp",
                kind: ParamKind::Text { max: 80 },
                required: false,
            },
            color_param("error_color", "Màu dòng Lỗi", "#FFC7CE"),
            color_param("warning_color", "Màu dòng Cảnh báo", "#FFEB9C"),
            color_param("info_color", "Màu dòng Thông tin", "#BDD7EE"),
        ],
    },
    NodeSpec {
        kind: "output.store_run",
        label: "Lưu lần đối soát",
        description: "Bản cũ: kết quả giờ được gom tự động và lưu bằng nút “Lưu lần đối soát”.",
        excel: None,
        guide: "buoc-cu",
        status: NodeStatus::Legacy,
        inputs: &[input("findings", DataType::Findings)],
        outputs: FINDINGS_OUT,
        params: &[],
    },
];

const fn color_param(name: &'static str, label: &'static str, default: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label,
        kind: ParamKind::Color { default },
        required: false,
    }
}

/// `#RRGGBB` as a number; `None` for anything else.
#[must_use]
pub fn parse_color(value: &str) -> Option<u32> {
    let hex = value.strip_prefix('#')?;
    (hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(hex, 16).ok())
        .flatten()
}

/// Whether a step reads one workbook given for the run: "Tệp Excel", or
/// "Thư mục Excel" (CR-042 §4: that day's file of the folder), or several,
/// "Lấy cả thư mục".
#[must_use]
pub fn reads_workbook(kind: &str) -> bool {
    matches!(kind, "source.excel" | "source.folder" | "source.files")
}

/// LNK-003: whether a step reads the days of its folder into one table.
#[must_use]
pub fn merges_days(kind: &str, params: &Map<String, Value>) -> bool {
    kind == "source.folder" && params.get("mode").and_then(Value::as_str) == Some("merged")
}

/// The spec of a node type, if it is in the catalog.
#[must_use]
pub fn spec(kind: &str) -> Option<&'static NodeSpec> {
    CATALOG.iter().find(|spec| spec.kind == kind)
}
