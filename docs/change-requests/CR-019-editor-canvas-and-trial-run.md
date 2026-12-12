# CR-019 — Trình sửa sơ đồ: kéo canvas, thanh trên cùng, chạy thử bản nháp, khung bước dễ hiểu

| Thuộc tính     | Giá trị |
| -------------- | ------- |
| Ngày           | 09/12/2026 |
| Người yêu cầu  | Chủ dự án |
| Trạng thái     | `PROPOSED` 09/12/2026: yêu cầu của chủ dự án; đã code (`IN_REVIEW`), chờ thử tay |
| Thay đổi       | CR-005 "mọi lần chạy đều lưu, không có chạy thử": thêm **Chạy thử bản đang sửa**, không lưu gì (§3.7) |
| Không thay đổi | Lần chạy của phiên bản đã lưu vẫn luôn lưu (CR-005); bộ tiêu chí, cấu hình đối soát, khai báo cột; dữ liệu đã lưu |

## 1. Yêu cầu

Chủ dự án (09/12/2026), tóm tắt:

1. Canvas kéo bằng chuột trực tiếp, không chỉ cuộn bằng bàn di hai ngón.
2. Thêm một bước thì mở ngay hộp cấu hình của nó.
3. Bước mới đứng giữa phần canvas đang nhìn thấy, không lệch sang một bên.
4. Canvas rộng theo màn hình người dùng, có sẵn một khoảng quanh các bước để kéo không bị giật; không cố định kích thước.
5. Vì sao "Lưu thành phiên bản" không bấm được.
6. Hai cột bên được thu gọn / mở; tên quy trình lên thanh trên cùng (bỏ chữ "Sửa quy trình"), có nút bút mở hộp tên + mô tả; "Kiểm tra · hợp lệ" thành nhãn trên thanh, xanh là hợp lệ, đỏ là còn lỗi, bấm vào xem lỗi.
7. Nút chạy thử bản nháp: chạy tùy ý, không lưu, sai hay lỗi cũng được để người dùng biết mà sửa.
8. Nút "Lần chạy" luôn ở góc trên phải của canvas, không lọt vào khung bên nào.
9. Mọi khung bên phải (xem và sửa) đều có nút đóng.
10. Khung bước ở màn xem sơ đồ hiện đủ thông tin, đọc vào hiểu bước làm gì; cho mọi loại bước.

## 2. Trả lời câu 5

Nút "Lưu thành phiên bản" chỉ bấm được khi sơ đồ hợp lệ **và khác** phiên bản gốc. Sửa cột, cấu hình đối soát hay bộ tiêu chí trong hộp thoại của bước lưu thành **phiên bản riêng của cấu hình đó** và lần chạy sau dùng ngay (bước không ghim phiên bản thì dùng bản mới nhất, CR-005); sơ đồ không đổi nên trình sửa báo "Chưa có thay đổi nào" và khóa nút. Đây là hành vi đúng nhưng không nói ra. Sửa: lý do khóa nút hiện ngay trong khung Thuộc tính và trên nút; thông báo sau khi lưu cấu hình bước ghi "dùng ngay cho lần chạy sau".

## 3. Đã làm (09/12/2026)

| # | Thay đổi | Chỗ |
| --- | --- | --- |
| 3.1 | Kéo chỗ trống trên canvas để di chuyển (con trỏ mũi tên thường; mũi tên bốn chiều khi đang kéo và trên bước, vì bàn tay "grab" của Windows màu trắng); bấm chỗ trống mà không kéo thì bỏ chọn | `WorkflowCanvas.tsx` |
| 3.2 | Vùng vẽ ở mức thu phóng cố định rộng hơn các bước đúng một khung nhìn mỗi phía, lớn dần khi bước ra mép; lớn về trái / lên trên thì cuộn bù để màn không nhảy; mở ra và đổi thu phóng thì các bước nằm giữa | `WorkflowCanvas.tsx` |
| 3.3 | "Thêm" đặt bước vào giữa phần đang nhìn, lệch chéo 40 px nếu chỗ đó đã có bước | `WorkflowEditor.tsx` |
| 3.4 | ~~Thêm Tệp Excel / Đối soát / Kiểm tra mở ngay hộp cấu hình của bước~~ — bỏ theo chủ dự án 10/12/2026: bước mới chỉ hiện trên canvas, không tự chọn; hộp cấu hình mở khi người dùng chọn bước và bấm sửa | `WorkflowEditor.tsx` |
| 3.5 | Thanh trên cùng: tên quy trình, nút bút (hộp Tên và mô tả), "Sửa từ vN", nhãn kiểm tra (Hợp lệ / n lỗi, bấm xem danh sách lỗi). Không có nút thu gọn trên thanh (chủ dự án 09/12/2026): danh mục bước gấp bằng một tab trên mép trái-trên của canvas, dính vào danh mục khi mở, về mép canvas khi gấp; khung thuộc tính đóng bằng nút đóng của nó, chọn một bước thì mở lại | `WorkflowEditor.tsx`, `styles.css` |
| 3.6 | Lý do "Lưu thành phiên bản" bị khóa, bằng lời (§2) | `WorkflowEditor.tsx` |
| 3.7 | "Chạy thử": chạy bản đang sửa trên tệp thật, chế độ thử, **không lưu kết quả, không ghi lần chạy**. Sơ đồ còn lỗi kiểm tra thì không chạy được (máy không chạy được đồ thị sai) và báo `WORKFLOW_INVALID`; bước lỗi hay thiếu tệp vẫn chạy và hiện từng bước | `workflow_store::run_draft`, lệnh `run_workflow_draft`, `RunWorkflowModal` |
| 3.8 | Nút "Lần chạy" dời sang trái khung bước khi khung mở; màn hẹp thì ẩn tới khi đóng khung | `WorkflowTab.tsx`, `styles.css` |
| 3.9 | Khung thuộc tính của trình sửa luôn có nút đóng (thu gọn); khung bước ở màn xem đã có nút đóng, trước bị nút "Lần chạy" che | `WorkflowEditor.tsx` |
| 3.10 | Khung bước ở màn xem: tóm tắt bằng lời theo loại bước. Tệp Excel: khai báo, trang tính, dòng tiêu đề, gom theo, các cột và kiểu. Đối soát: cấu hình, cột ghép, các phép so sánh, báo khi chỉ có một bên. Kiểm tra: bộ tiêu chí, từng quy tắc với mức. Bấm chạy, Gộp kết quả, Lưu lần đối soát: một câu. Mọi bước: nhận từ / gửi tới, kèm tên cấu hình. Tham số thô chỉ còn ở chế độ Kỹ thuật | `StepSummary.tsx` |
| 3.11 | (Chủ dự án 10/12/2026) Dây chạy vẫn chạy khi Windows tắt "Animation effects" (trình duyệt báo giảm chuyển động). Sơ đồ ở cả màn xem và trình sửa mở ra thấy đủ mọi bước (tự chọn mức thu phóng ≤ 100 %, thấp nhất 25 %) và căn giữa lại cho tới khi người dùng chạm vào canvas; trước đây căn giữa trước khi các bước nạp xong nên rơi vào vùng trống. Ẩn thanh cuộn; màn xem kéo nền để di chuyển. Ctrl + lăn chuột thu phóng quanh con trỏ; Ctrl + = / − phóng to/thu nhỏ; Ctrl + 0 vừa khung. Kích thước SVG đặt bằng CSS | `WorkflowCanvas.tsx`, `WorkflowDiagram.tsx`, `ZoomControls.tsx` (`useCanvasZoom`), `lib/zoom.ts` (`fitZoom`, mức 25 %), `WorkflowEditor.tsx`, `WorkflowTab.tsx`, `styles.css` |
| 3.12 | (Chủ dự án 10/12/2026) Hộp Cấu hình đối soát: "Gom dòng trước khi so" thành "Mỗi tệp đem ra so thế nào" với hai câu hỏi rõ (Đem ra so: mỗi đơn một dòng / từng dòng hàng; Khi một mã có nhiều dòng: báo mã lặp / cộng các dòng cùng mã). Mỗi phép so là một thẻ: mã + loại + Xóa trên cùng, hai bên thẳng cột quanh dấu =, tùy chọn ở dưới. Khung bên phải đổi tên "Thử trên tệp mẫu" kèm câu giải thích. Vạch giữa khung cấu hình và khung xem trước kéo được (và ← / →), nhớ độ rộng, áp cho mọi hộp có khung xem trước | `TableReconcileModal.tsx`, `ui/dialog.tsx`, `styles.css` |
| 3.13 | (Chủ dự án 10/12/2026) Dấu = ở giữa hai bên theo chiều dọc. Kéo bước từ danh mục thả vào canvas chạy trong app desktop: tắt `dragDropEnabled` của cửa sổ Tauri (trên Windows nó giữ mọi sự kiện kéo-thả để nhận tệp nên webview không nhận được lệnh thả; app không dùng thả tệp). Kéo một bước không còn rung: trong lúc kéo, mép vùng vẽ đứng yên, chỉ nới khi bước tới sát mép. Kéo dây thả lên bất kỳ chỗ nào của một bước nhận được thì viền bước sáng lên và thả ra là nối vào cổng vào đầu tiên còn trống đúng kiểu (`dropTarget`). Câu báo thiếu cột Tiền nói rõ khi lý do là bảng theo đơn (chỉ có cột Nhóm theo, Giá trị của nhóm, cột tính) | `TableReconcileModal.tsx`, `lib/reconcileSet.ts`, `WorkflowCanvas.tsx`, `lib/workflowEditor.ts`, `tauri.conf.json`, `styles.css` |
| 3.14 | (Chủ dự án 10/12/2026) Gõ chữ bị giật: ô "Ghi chú cho phiên bản" thôi điều khiển bằng state (mỗi phím vẽ lại cả trình sửa, 12–31 ms, có lúc 2 s; nay ~0,2 ms); sơ đồ được `memo`, các hàm xử lý ổn định, nên gõ ở thanh và khung bên không vẽ lại canvas | `WorkflowEditor.tsx`, `WorkflowCanvas.tsx` |
| 3.15 | (Chủ dự án 10/12/2026) Kéo bước từ danh mục bằng con trỏ (khối bước đi theo chuột, thả trên canvas là thêm, Esc là thôi), không dùng kéo-thả HTML vì webview desktop có thể chặn. Hai bên phép so là hai khung cao bằng nhau, dấu = đậm nằm chính giữa. Bước "Có lỗi" cho biết lý do: rê chuột vào bước, hoặc chọn bước để xem danh sách lỗi trong khung thuộc tính | `WorkflowEditor.tsx`, `WorkflowCanvas.tsx`, `styles.css` |

Chỉ hiển thị: không tính lại số tiền nào ở giao diện.

## 4. Kiểm chứng

- `cargo test --workspace`: thêm `a_draft_runs_as_a_trial_and_stores_nothing` (không có dòng nào trong `workflow_run`, `audit_run`, `audit_finding`, `record_outcome`; thiếu tệp là bước lỗi; sơ đồ sai trả `WORKFLOW_INVALID`), lệnh mới bị từ chối từ nguồn ngoài.
- e2e: kéo nền, vùng vẽ rộng hơn khung, bước mới ở giữa và không tự mở hộp, gấp hai cột, nhãn kiểm tra, chạy thử, lý do khóa nút, khung bước + nút Lần chạy, nút đóng khung thuộc tính.

## 5. Còn lại

- Thử tay trên app desktop với tệp thật (`docs/testing/manual-test-WF-130.md` thêm mục CR-019).
- Thanh trên cùng xuống hai dòng khi cửa sổ hẹp hơn khoảng 1 500 px; chưa gom nút vào menu.
- Thu phóng bằng Ctrl + lăn chuột chưa có (không thuộc yêu cầu).
