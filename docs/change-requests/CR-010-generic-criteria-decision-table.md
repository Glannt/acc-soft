# CR-010 — Bộ tiêu chí dùng chung cho nhiều mục đích: thêm cách kiểm tra "Theo bảng" và phép so mẫu ký tự `*`

| Thuộc tính | Giá trị |
|---|---|
| Mã | CR-010 |
| Ngày | 2026-12-07 |
| Người yêu cầu | Chủ dự án (góp ý về WF-105, 07/12/2026) |
| Trạng thái | `PROPOSED`. Chờ chủ dự án duyệt thiết kế §4 và các quyết định ở §7 |
| Thay thế | Phần giao diện và định dạng lưu `PREFIX_TABLE` của WF-105 (CR-008 §4.4). Quy tắc DT- / DN- của §4.4 vẫn giữ nguyên ý nghĩa; nó trở thành **một cách dùng** của bảng chung |
| Không thay đổi | `spec.md`, `business-rules.md`, `plan.md`, ADR, golden fixtures. Không cần migration CSDL (JSON trong `config_definition`, như WF-091 và WF-105) |
| Hoãn | CR-009 phần A (bấm Lưu có tạo phiên bản mới hay không): bàn sau |

## 1. Góp ý (tóm tắt)

- Không nên tách "Kiểm tra theo mã nhân viên" thành một cách kiểm tra riêng. Bộ tiêu chí phải phục vụ được nhiều mục đích, càng dynamic càng tốt.
- Bộ tiêu chí cần làm được ba kiểu: theo từng dòng, theo nhóm, **theo cột**.
- "Theo cột" giống bảng mã nhân viên, nhưng không cố định "phải khác 0 / phải bằng 0":
  - Người dùng chọn **cột chính** (ví dụ Nhân viên) và các **cột điều kiện**.
  - Mỗi cột có kiểu dữ liệu (chữ, số…), và phép so đi theo kiểu dữ liệu.
  - Với cột chữ: so theo mẫu ký tự của app. `DT-*` = bắt đầu bằng `DT-`, phía sau là gì cũng được. `*-HN` = phía trước là gì cũng được, phải kết thúc bằng `-HN`.

## 2. Vì sao WF-105 đang tách riêng

WF-105 làm sát đúng quyết định CR-008 §4.4: mỗi dòng gồm mẫu, một cột ≠ 0, một cột = 0. Để làm nhanh, giao diện và JSON được dựng theo đúng hình dạng đó.

Bên trong, lõi đã **dịch bảng đó thành các luật thường** (`RULES` dùng `PREFIX_IN`, `HAS_VALUE`, `BETWEEN 0 0`). Bộ máy tiêu chí vốn là một, chỉ phần nhập liệu bị đóng khung cho một mục đích. Góp ý đúng: phải mở phần nhập liệu ra để bảng dùng được cho mọi mục đích.

## 3. Hiện trạng bộ tiêu chí (để đối chiếu)

| Thành phần | Đang có |
|---|---|
| Phạm vi (`grain`) | `ROW` (từng dòng), `GROUP` (nhóm theo cột khóa; tiêu chí trên cột dòng cần "bất kỳ dòng / mọi dòng"). Trên tệp có bảng theo đơn: chọn bảng dòng hoặc bảng theo đơn (`table`) |
| Tiêu chí (`criteria`) | cột hoặc nhóm cột + phép thử + cách hiểu ô trống (`on_missing`) |
| Phép thử | chữ / mã: `CONTAINS_KEYWORD`, `EQUALS`, `IN_LIST`, `PREFIX_IN` (chỉ mã). Số: `GT`, `LT`, `BETWEEN`. Mọi kiểu: `HAS_VALUE`, `IS_EMPTY` |
| Cách kết hợp (`combination`) | `EXPRESSION` (VÀ / HOẶC / KHÔNG), `CLASSIFY`, `RULES` (nhiều luật, mỗi luật có câu và mức độ — WF-091), `PREFIX_TABLE` (WF-105) |
| Logic | ba giá trị: Đúng / Sai / Không xác định; ô không hợp lệ luôn Không xác định |

## 4. Thiết kế đề xuất

### 4.1. Một bộ tiêu chí, hai cách viết luật

| Cách kiểm tra | Dùng khi | Lưu (`combination.kind`) |
|---|---|---|
| **Theo luật** (đang có) | Mỗi luật là một biểu thức VÀ / HOẶC / KHÔNG trên các tiêu chí | `RULES` (và `EXPRESSION` / `CLASSIFY` cũ) |
| **Theo bảng** (mới) | Nhiều trường hợp cùng hình dạng: chọn một trường hợp theo giá trị cột chính, rồi kiểm các cột điều kiện | `DECISION_TABLE` |

Cả hai cách dùng chung phạm vi (từng dòng / theo nhóm / bảng theo đơn), cùng danh sách phép thử, cùng logic ba giá trị và cùng cách ghi kết quả (`record_outcome`, `criterion_result`, `audit_finding`). "Kiểm tra theo mã nhân viên" bị bỏ khỏi danh sách cách kiểm tra.

### 4.2. Bảng (DECISION_TABLE)

Người dùng khai báo:

1. **Cột chính** (một cột bất kỳ): giá trị của nó chọn dòng bảng áp dụng cho bản ghi.
2. **Cột điều kiện** (1–10 cột bất kỳ, kiểu gì cũng được). Mỗi cột chọn cách hiểu ô trống: Không xác định / Sai / Đúng, mặc định theo §4.4.
3. **Dòng bảng** (1–50). Mỗi dòng gồm:
   - một ô cho cột chính: phép thử để khớp, thường là mẫu `*`;
   - mỗi cột điều kiện một ô: phép thử bản ghi phải thỏa, hoặc để trống = không xét;
   - tên trường hợp (ví dụ "Đơn tỉnh"), câu kết quả (câu trung tính, có câu mặc định), mức độ.
4. **Không khớp dòng nào**: có báo hay không, mức độ (giữ cách WF-105 đã duyệt: mặc định báo, mức Thông tin, tên "Chưa xác định loại").
5. **Không đủ dữ liệu**: mức độ (giữ như WF-105: mặc định Thông tin, câu "Dữ liệu chưa đủ để kết luận — cần xác minh với chứng từ nguồn").

Cách chạy, cho mỗi bản ghi (dòng hoặc nhóm):

1. Đi từ dòng bảng đầu tới cuối; dòng đầu tiên mà ô cột chính **Đúng** là dòng áp dụng.
   - Ô cột chính **Không xác định** (ô không hợp lệ) → bản ghi "Không đủ dữ liệu", dừng.
   - Ô cột chính trống → không khớp mẫu nào, trừ khi người dùng viết ô là "trống".
2. Có dòng áp dụng: mọi ô điều kiện Đúng → **Đạt**. Có ô Sai → **Không đạt**, kèm câu và mức của dòng đó, liệt kê từng cột sai. Không ô nào Sai nhưng có ô Không xác định → **Không đủ dữ liệu**.
3. Không dòng nào áp dụng → "Chưa xác định loại" nếu bật báo; tắt thì Đạt và không ghi kết quả.

Lõi dịch bảng thành `RULES`, như WF-105 đang làm. Mỗi dòng là một luật: `khớp dòng này VÀ không khớp các dòng trước VÀ KHÔNG(mọi ô điều kiện)`. Vì vậy không cần bộ máy mới, và kết quả từng ô vẫn ghi vào `criterion_result` để biết vì sao một đơn không đạt.

Ví dụ: quy tắc DT- / DN- (CR-008 §4.4) viết bằng bảng:

| Nhân viên (cột chính) | Ghi nợ | Thực thu | Tên | Mức độ |
|---|---|---|---|---|
| khớp mẫu `DT-*` | ≠ 0 | = 0 | Đơn chậm | Cảnh báo |
| khớp mẫu `DN-*` | = 0 | ≠ 0 | Đơn nhanh | Lỗi |
| *(không khớp dòng nào)* | | | Chưa xác định loại | Thông tin |

Ví dụ khác, cũng dùng chính bảng đó (chỉ minh họa, chưa phải quy tắc được duyệt):

| Phương thức (cột chính) | Thực thu | Ghi nợ | Tên |
|---|---|---|---|
| khớp mẫu `*chuyển khoản*` | > 0 | = 0 | CK phải thu đủ |
| là một trong (TM, Tiền mặt) | ≥ 0 | | Tiền mặt |

### 4.3. Phép thử mới

| Phép thử | Kiểu cột | Ý nghĩa | Lưu |
|---|---|---|---|
| **Khớp mẫu** | chữ, mã | Một hoặc nhiều mẫu; đúng khi khớp ít nhất một. `*` = "mọi chuỗi, kể cả rỗng". `DT-*` bắt đầu bằng, `*-HN` kết thúc bằng, `*abc*` có chứa, `DT` đúng bằng. Không phân biệt hoa thường; bỏ khoảng trắng hai đầu ô | `MATCHES { patterns }` |
| **Bằng / Khác** (số) | tiền, số lượng, % | `= x`, `≠ x` | `NUM_EQ { value }`, `NUM_NE { value }` |
| **≥ / ≤** (số) | tiền, số lượng, % | bao gồm biên | `GTE { value }`, `LTE { value }` |
| **Khác** (chữ) | chữ, mã | phủ định của Bằng | `NOT_EQUALS { value }` |

- Đây là mẫu `*` của app, **không phải regex**. Regex do người dùng nhập có thể chạy rất lâu và khó đọc; `AGENTS.md` §5 yêu cầu phép thử phải được giới hạn. Mẫu `*` được so bằng thuật toán tuyến tính, tối đa 40 ký tự mỗi mẫu và 20 mẫu mỗi ô.
- `PREFIX_IN` cũ vẫn chạy cho các bộ đã lưu. Trong giao diện, "Bắt đầu bằng" được thay bằng "Khớp mẫu `X*`".
- "Khớp mẫu" và các phép số mới cũng dùng được trong cách **Theo luật**, không chỉ trong bảng.

### 4.4. Ô trống — mặc định theo phép thử (khái quát quyết định WF-105 đã duyệt)

| Phép thử | Ô trống mặc định |
|---|---|
| `≠ 0` hoặc "có giá trị" | Sai (đã duyệt WF-105 #2) |
| `= 0`, các phép so số khác, khớp mẫu, bằng / khác chữ | Không xác định (đã duyệt WF-105 #2; ADR-012 §4) |
| "trống" | Đúng |

Người dùng đổi được cách hiểu ô trống cho từng cột điều kiện, như `on_missing` hiện nay. Ô không hợp lệ luôn Không xác định. Nếu ô kia của cùng dòng đã Sai thì kết quả là Không đạt (đã duyệt WF-105 #3; logic ba giá trị cho ra đúng như vậy).

### 4.5. JSON lưu trong `config_definition` (kind `CRITERIA_SET`)

```json
{
  "name": "Loại đơn theo mã nhân viên",
  "grain": { "kind": "ROW" },
  "table": "LINE",
  "criteria": [],
  "combination": {
    "kind": "DECISION_TABLE",
    "key_column": "staff_name",
    "columns": [
      { "column": "debt",     "on_missing": null },
      { "column": "received", "on_missing": null }
    ],
    "rows": [
      { "id": "dt", "name": "Đơn chậm", "severity": "WARNING",
        "key":   { "op": "MATCHES", "patterns": ["DT-*"] },
        "cells": { "debt": { "op": "NUM_NE", "value": "0" }, "received": { "op": "NUM_EQ", "value": "0" } },
        "message": "Nhân viên mã DT-: Ghi nợ cần khác 0 và Thực thu cần bằng 0 — cần kiểm tra" }
    ],
    "unmatched": { "report": true, "severity": "INFO" }
  },
  "severity": { "INSUFFICIENT_DATA": "INFO" },
  "message": "Dữ liệu chưa đủ để kết luận — cần xác minh với chứng từ nguồn"
}
```

- `on_missing: null` = dùng mặc định §4.4.
- Với phạm vi `GROUP`, mỗi cột điều kiện của bảng dòng có thêm `quantifier` (bất kỳ dòng / mọi dòng), như tiêu chí hiện nay. Cột chính phải là cột khóa nhóm hoặc cột của bảng theo đơn.

### 4.6. Bộ đã lưu

- Bộ `PREFIX_TABLE` (WF-105) đã lưu: vẫn đọc và chạy đúng như cũ, SHA-256 không đổi. Mở trong modal thì hiện ra dưới dạng bảng chung với cùng nội dung. Lưu lại thì thành phiên bản mới kiểu `DECISION_TABLE`. Phiên bản cũ và các lần chạy cũ giữ nguyên.
- Bộ `EXPRESSION` / `CLASSIFY` / `RULES`: không đổi.

### 4.7. Giao diện (modal Kiểm tra)

- **Phạm vi:** Từng dòng / Theo nhóm (cột khóa) / Bảng theo đơn (như hiện nay).
- **Cách kiểm tra:** **Theo luật** | **Theo bảng**. Bỏ lựa chọn "Kiểm tra theo mã nhân viên".
- **Theo bảng:**
  - Ô chọn **Cột chính**; nút **+ Thêm cột điều kiện**. Mỗi cột là một tiêu đề bảng, kèm kiểu dữ liệu và "Ô trống là…".
  - Mỗi dòng: ô cột chính (chọn phép thử theo kiểu cột, rồi gõ mẫu, ví dụ `DT-*`), mỗi ô điều kiện (phép thử + giá trị, hoặc "— không xét —"), Tên, Mức độ, Câu kết quả (thu gọn, mở được). Có nút ↑ ↓ đổi thứ tự (thứ tự quyết định dòng nào áp dụng) và nút Bỏ dòng.
  - Dưới bảng: checkbox "Không khớp dòng nào → báo 'Chưa xác định loại'" + mức độ.
- **Xem kết quả** (xem trước): như hiện nay; mỗi bản ghi ghi rõ đang theo dòng bảng nào.
- Gợi ý ngay khi gõ:
  - mẫu không có `*` → "khớp đúng bằng";
  - mẫu bị dòng trên che hết (ví dụ `DT-*` nằm dưới `D*`) → cảnh báo "dòng này không bao giờ được dùng".

## 5. Không làm trong CR này

- Regex đầy đủ.
- So cột với cột trong ô bảng (ví dụ "Thực thu = Tổng tiền đơn"). Hiện làm được bằng cột tính (WF-089 / WF-092); để CR sau nếu cần.
- Danh mục giá trị dùng chung (`VALUE_LIST`, CR-008 §4.1).
- Bấm Lưu có tạo phiên bản mới hay không (CR-009 phần A).

## 6. Task

| Task | Nội dung | Phụ thuộc | Tiêu chí xong |
|---|---|---|---|
| WF-109 | Lõi: phép thử `MATCHES` (mẫu `*`, tuyến tính, giới hạn độ dài / số mẫu), `NUM_EQ`, `NUM_NE`, `GTE`, `LTE`, `NOT_EQUALS`; kiểm tra kiểu cột; ô trống theo §4.4 | Duyệt CR-010 | Test lõi: `DT-*`, `*-HN`, `*abc*`, không `*`, hoa thường, khoảng trắng, ô trống / không hợp lệ; mẫu quá dài bị từ chối; bộ cũ không đổi SHA-256 |
| WF-110 | Lõi: `combination.kind = DECISION_TABLE` (§4.2, §4.5) dịch thành `RULES`; dòng đầu tiên khớp được áp dụng; Chưa xác định loại; Không đủ dữ liệu; phạm vi `ROW` / `GROUP` / bảng theo đơn; `PREFIX_TABLE` cũ đọc được và chuyển sang bảng (§4.6). IPC xem trước trả tên dòng áp dụng | WF-109 | Test lõi: viết lại toàn bộ ca của `staff_prefix_test.rs` bằng bảng cho cùng kết quả; thứ tự dòng; ô "không xét"; nhóm với bất kỳ / mọi dòng; bộ `PREFIX_TABLE` đã lưu chạy như cũ; chạy Tệp Excel → Kiểm tra → Lưu rồi đọc lại |
| WF-111 | Giao diện: modal Kiểm tra "Theo luật / Theo bảng" (§4.7), thay `StaffPrefixTable`; phép thử mới trong "Theo luật" | WF-110 | Playwright: tạo bảng DT- / DN- như ví dụ §4.2, thêm / bỏ / đổi thứ tự cột và dòng, cảnh báo dòng bị che, mở lại đúng bảng; mở bộ `PREFIX_TABLE` cũ thấy đúng nội dung |
| WF-112 | Tài liệu: `manual-test-WF-111.md` (đường đi bấm tới bảng, cơ chế, dữ liệu thử DT- / DN- và một ví dụ khác); thay `manual-test-WF-105.md` (đánh dấu thay thế); thay WF-108 | WF-111 | Chủ dự án mở được bảng theo hướng dẫn và kiểm thử tay trên app desktop |

Thứ tự: WF-109 → WF-110 → WF-111 → WF-112. Theo yêu cầu (07/12/2026), lần này chỉ viết spec / plan / task, chưa code và chưa chạy test.

## 7. Cần chủ dự án quyết định

1. **Thứ tự dòng thay cho "cấm chồng mẫu"** (đổi quyết định WF-105 #1 đã duyệt): với mẫu `*` ở cả đầu lẫn cuối (`DT-*`, `*-HN`), không phải lúc nào cũng nói trước được hai mẫu có chồng nhau hay không. Đề xuất: dòng đầu tiên khớp được áp dụng, dòng bị che hết thì cảnh báo. Đồng ý?
2. **Mẫu chỉ có `*`**, không có `?`, không regex, không cách gõ chữ `*` thật. Đồng ý?
3. **"Theo cột" = "Theo bảng"**: hiểu "theo cột" là bảng cột chính + cột điều kiện như §4.2, dùng được với cả phạm vi từng dòng và theo nhóm. Đúng ý chưa?
4. **Bộ `PREFIX_TABLE` cũ**: chuyển sang bảng khi mở và lưu lại (§4.6). Đồng ý, hay muốn giữ chế độ cũ song song?
