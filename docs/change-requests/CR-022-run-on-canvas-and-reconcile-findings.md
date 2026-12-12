# CR-022 — Xem lần chạy trên sơ đồ; bước Đối soát tự báo phép so không khớp

| Thuộc tính     | Giá trị |
| -------------- | ------- |
| Ngày           | 10/12/2026 |
| Người yêu cầu  | Chủ dự án |
| Trạng thái     | `PROPOSED` 10/12/2026. §3.1–§3.3 đã code (`IN_REVIEW`). §3.4 chủ dự án đồng ý làm 10/12/2026 (“làm đi”), đã code (`IN_REVIEW`); chưa có golden test được kế toán duyệt nên **chưa dùng chính thức** |
| Thay đổi       | CR-015 §3.2 (trang lần chạy "không có canvas"); WF-104 / CR-008 (bước Đối soát chỉ báo mã có ở một bên) |
| Không thay đổi | Số liệu, công thức đối soát, cách lưu lần chạy; lần chạy cũ đọc như cũ |

## 1. Yêu cầu

Chủ dự án (10/12/2026), tóm tắt:

1. Chạy thử hay chạy thật đều xem được kết quả trên sơ đồ: mỗi bước ra gì.
   - Bấm vào bước thì kết quả hiện ở khung bên phải. Khung này kéo rộng hoặc hẹp được.
   - Có nút phóng to sơ đồ ra toàn màn hình.
2. Đoạn giải thích "Quy tắc" trong hộp Bộ tiêu chí khó hiểu, cần viết lại.
3. Vì sao đã có phép so trong bước Đối soát mà vẫn phải thêm bước Kiểm tra mới ra kết quả? Phép so đã cho đúng / sai trên từng mã rồi.

## 2. Hiện trạng

- **Trang lần chạy (CR-015 §3.2):** bên trái là danh sách bước, ở giữa là bảng kết quả, không có sơ đồ.
- **Chạy thử (CR-019 §3.7):** chỉ có một danh sách phát hiện, không cho biết phát hiện nào thuộc bước nào.
- **Bước Đối soát** có hai cổng ra:
  - **Bảng đối soát**: mỗi mã một dòng. Mỗi phép so có cột trái, phải, chênh lệch và kết quả (đúng / sai / chưa đủ dữ liệu). Cổng này đi vào bước Kiểm tra.
  - **Kết quả đối soát**: phát hiện **chỉ cho mã có ở một bên**, và chỉ khi bật "Chỉ có ở bên trái / phải" trong hộp cấu hình (WF-104). Cổng này đi vào Gộp kết quả.

  Phép so **sai không tự thành phát hiện**. Muốn báo thì phải có một bước Kiểm tra đọc bảng đối soát (thiết kế CR-008, Q-3: bảng đối soát chỉ đọc, bước Kiểm tra quyết định cái gì là phát hiện và ở mức nào).

## 3. Thay đổi

### 3.1 Trang lần chạy: sơ đồ và khung kết quả (đã code)

- Bên trái là sơ đồ của đúng phiên bản đã chạy. Mỗi bước có trạng thái và số bản ghi vào / ra.
- Bên phải là khung kết quả:
  - Chưa chọn bước: hiện bảng kết quả và danh sách phát hiện của cả lần chạy.
  - Chọn một bước: hiện chi tiết của bước đó và các phát hiện của nó.
- Vạch giữa hai khung kéo được (30–80 %), dùng được phím ← / →, bấm đúp để về mặc định. Độ rộng được nhớ.
- Nút **Phóng to toàn màn hình** ở góc sơ đồ. Esc thu lại; Esc lần nữa bỏ chọn bước; Esc lần nữa quay về sơ đồ quy trình.
- Thu phóng như màn sơ đồ: Ctrl + lăn chuột, nút − / + / Vừa khung.

### 3.2 Chạy thử: kết quả trên sơ đồ (đã code)

- Sau khi chạy thử, hộp chạy hiện sơ đồ của bản đang sửa, kèm trạng thái và số bản ghi của từng bước.
- Bấm vào một bước thì khung bên phải hiện trạng thái, mã lỗi nếu có, và các phát hiện của riêng bước đó.
- Để làm được điều này, lệnh chạy từ trình sửa (`run_workflow_draft`, `run_workflow_from_editor`) trả thêm mã phát hiện của từng bước (`ruleCodes`), lấy theo đúng cách lần chạy đã lưu đang làm (`workflow::rule_codes`).

### 3.3 Lời giải thích quy tắc (đã code)

Đoạn "2. Quy tắc" trong hộp Bộ tiêu chí giờ nói rõ:

| Lựa chọn | Nghĩa |
| -------- | ----- |
| **Bắt buộc có** | Tiêu chí phải đúng; sai thì báo |
| **Cấm có** | Tiêu chí phải sai; đúng thì báo |
| **Tùy chọn** | Đúng hay sai đều đạt, không bao giờ báo |

Thêm vào đó:
- "Nếu" không đúng thì quy tắc bỏ qua dòng đó, trừ khi bật "Ngược lại".
- Không có "Nếu" thì quy tắc áp dụng cho mọi dòng.
- Có ví dụ báo khi hai bên lệch: để trống "Nếu", "Thì" chọn tiêu chí so hai bên và đặt là **Bắt buộc có**.

### 3.4 Bước Đối soát tự báo phép so không khớp (đã code, chờ golden test)

Trong hộp Cấu hình đối soát, mỗi phép so có thêm lựa chọn **"Khi không khớp thì báo"**:
- không báo (như hiện nay), hoặc
- báo ở mức Cảnh báo / Lỗi (mức theo Q-22.2).

Khi bật:
- Mỗi mã có phép so **sai** thành một phát hiện trên cổng **Kết quả đối soát**. Phát hiện ghi mã, giá trị hai bên, chênh lệch và dòng nguồn, với lời trung tính "Chênh lệch cần kiểm tra".
- Mỗi mã có phép so **chưa đủ dữ liệu** được báo riêng là "Dữ liệu chưa đủ để kết luận" (Q-22.1). Không gộp với "sai".

Khi đó, đối soát thông thường chỉ cần: Tệp Excel → Đối soát → Gộp kết quả → Lưu. Bước Kiểm tra sau Đối soát chỉ còn dùng khi điều kiện phức tạp (ví dụ chỉ báo khi chênh lệch trên một ngưỡng đã được duyệt, hay chỉ cho một kênh bán).

Ảnh hưởng:
- **Bộ đối soát cũ:** lựa chọn mặc định là "không báo", nên lần chạy cũ và cấu hình cũ cho kết quả y như trước.
- **Nghiệp vụ:** đây là thay đổi cách sinh phát hiện (AGENTS.md §12). Cần chủ dự án duyệt mức báo, và golden test cho phát hiện mới trước khi dùng thật.

Đã code:
- Lựa chọn lưu trong phép so: `comparisons[].report` (mức báo). Không bật thì không ghi trường này, nên bộ cũ giữ nguyên nội dung và mã băm.
- Mỗi phát hiện có:
  - giá trị hai bên, lấy từ bảng đối soát, không tính lại (`actual` = bên trái, `expected` = bên phải, `difference` = chênh lệch của bảng);
  - dòng nguồn của cả hai tệp;
  - mã lý do `COMPARISON_MISMATCH` hoặc `INSUFFICIENT_DATA`;
  - tên phép so ghép từ nhãn cột, ví dụ "Thành tiền = Thực thu + Ghi nợ".
- Khi bộ đối soát có báo mà cổng Kết quả chưa nối tới Lưu lần đối soát, bước dừng với `FINDINGS_NOT_STORED`, như WF-104.

## 4. Câu hỏi cho chủ dự án

Ngày 10/12/2026 chủ dự án đồng ý làm (“làm đi”) theo các đề xuất dưới đây:
- Q-22.1 làm theo đề xuất.
- Q-22.2 người dùng chọn mức cho từng phép so; khi bật, mức gợi ý sẵn là Cảnh báo, như "Chỉ có ở bên…".
- Q-22.3 chưa làm phần nhắc trùng.

- **Q-22.1** Phép so "chưa đủ dữ liệu", ví dụ mã chỉ có ở một bên, có báo cùng lúc với "Chỉ có ở bên trái / phải" không? Đề xuất: không, để khỏi báo hai lần cho cùng một mã. Mã chỉ có một bên do "Chỉ có ở bên…" báo; "chưa đủ dữ liệu" chỉ báo khi mã có ở cả hai bên mà ô tiền trống hoặc không đọc được.
- **Q-22.2** Mức báo mặc định khi bật là Cảnh báo hay Lỗi?
- **Q-22.3** Nếu một bộ đối soát đã bật tự báo mà vẫn có bước Kiểm tra cùng so như vậy, app có nhắc là trùng không? Đề xuất: có, chỉ nhắc, không chặn.

## 5. Công việc

| Mã | Việc | Trạng thái |
| -- | ---- | ---------- |
| WF-192 | Trang lần chạy: sơ đồ, khung kết quả kéo được, toàn màn hình (§3.1) | `IN_REVIEW` |
| WF-193 | Chạy thử: kết quả trên sơ đồ; `ruleCodes` cho mỗi bước (§3.2) | `IN_REVIEW` |
| WF-194 | Lời giải thích quy tắc (§3.3) | `IN_REVIEW` |
| WF-195 | Bước Đối soát tự báo phép so không khớp (§3.4): `comparisons[].report`, lõi, giao diện, test | `IN_REVIEW`; còn golden test được kế toán duyệt và nhắc trùng (Q-22.3) |
| WF-197 | Chạy thử: khung kết quả của bước có bảng đối soát, bảng kiểm tra và cách bước đã đối soát | `IN_REVIEW` |
| WF-196 | Trang hướng dẫn sử dụng (xem `docs/plans/user-guide-site.md`) | Kế hoạch |
