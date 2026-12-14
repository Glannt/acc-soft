# Chỉ mục ADR / CR — đọc file này trước

Cập nhật: 09/12/2026. File ADR / CR gốc là nguồn chi tiết; file này là bản đồ: hướng đi hiện tại, CR nào còn hiệu lực, việc còn mở, việc đã bỏ.
Trạng thái task lấy từ [`docs/workflow/audit-workflow-plan.md`](workflow/audit-workflow-plan.md) và `tasks.md`.

---

## 1. Hướng đi hiện tại (một đoạn)

App offline một người dùng. Người dùng tự dựng **quy trình** trên canvas từ danh mục bước đóng (ADR-011): `source.excel` (tệp Excel tự khai báo cột, nhóm cột — CR-002, CR-003, CR-004) → `reconcile.tables` (đối soát hai bảng, theo dòng hoặc theo đơn, báo đơn chỉ có ở một tệp — CR-004, CR-008 A) → `check.criteria` (bộ tiêu chí **"Nếu – thì"** — CR-014) → `flow.merge_findings` → `output.store_run`. Không có duyệt định nghĩa hay "Đang dùng": bấm Lưu là phiên bản mới, bấm Chạy là chạy và lưu đúng phiên bản đang xem (CR-005). Cấu hình đối soát và bộ tiêu chí sửa trong hộp Cài đặt (CR-006). Giao diện Tailwind 4 + Radix (CR-012). Mọi phép tính tiền ở lõi Rust.

## 2. CR và ADR — hiệu lực

| Mã | Nội dung | Hiệu lực | Thay bởi / ghi chú |
| --- | --- | --- | --- |
| ADR-001…005 | Tauri 2, Rust, React + TS, SQLite, tiền số nguyên | Còn hiệu lực | — |
| ADR-011 | Engine quy trình, danh mục node đóng | Đã code | File vẫn ghi Proposed (G-5) |
| ADR-012 | Tệp Excel, đối soát, tiêu chí do người dùng khai báo | Còn hiệu lực, một phần lỗi thời | §5 (cổng chạy, duyệt) bị thay bởi CR-003, CR-005 — xem §5 dưới |
| CR-001 | Bộ luật đối soát cố định | **Hết dùng** | Bước đã gỡ (CR-005 Q-1) → [off-direction](change-requests/off-direction/README.md) |
| CR-002 | Tệp Excel do người dùng khai báo (W7) | Còn hiệu lực | Phần duyệt / "Đang dùng" bị thay bởi CR-003, CR-005 |
| CR-003 | Khai báo cột từ tệp thật, bỏ duyệt (W8) | Còn hiệu lực | Q-3 bị thay bởi CR-005 Q-2 |
| CR-004 | Đối soát theo đơn, nhóm cột, luật giảm giá (W9) | Còn hiệu lực | Luật SALE R1–R3 nay viết bằng CR-014 |
| CR-005 | Chỉ giữ thành phần dynamic, bỏ "Đang dùng" (W10) | Còn hiệu lực | Lệch `AGENTS.md` §5 (G-4) |
| CR-006 | Menu tài khoản, hộp Cài đặt (WF-100) | Còn hiệu lực | — |
| CR-007 | Bản nháp theo phiên bản (W11) | Còn hiệu lực | — |
| CR-008 | A: báo đơn chỉ có ở một tệp · B: bảng mẫu mã nhân viên | A còn hiệu lực; B **giao diện hết dùng** | B → CR-010 → CR-014; bộ đã lưu vẫn chạy, chỉ xem |
| CR-009 | A: Lưu không tạo phiên bản · B: màn xem lần chạy · C: tài liệu WF-105 | B xong; A chờ; C hết dùng | C → WF-112 → WF-128 |
| CR-010 | "Theo luật / Theo bảng", phép khớp chữ, phép so sánh | **Giao diện hết dùng** | Giao diện → CR-014. Còn dùng: phép khớp chữ (WF-109), so sánh / biểu thức số (WF-114) |
| CR-011 | Gỡ bảng nhập / đối soát cũ (W15) | Xong | — |
| CR-012 | Tailwind 4 + shadcn/ui + Radix (W16) | Còn hiệu lực | Thiếu file ADR-013 |
| CR-013 | Chạy theo thư mục | **Khác hướng đi** | [off-direction](change-requests/off-direction/README.md) |
| CR-014 | Bộ tiêu chí "Nếu – thì" (W17) | Còn hiệu lực, đang làm | Thay giao diện CR-010 |
| CR-015 | Hệ thiết kế Navy / Blue mọi màn hình (W18) | `APPROVED` 09/12/2026, WF-130 `IN_REVIEW` | Thay bảng màu giấy / đỏ rượu (CR-012 Q-4) |
| CR-016 | Đối soát N tệp; Tệp Excel đọc nhiều tệp (W19) | `PROPOSED` 09/12/2026; tách theo CR-018: tệp nhiều ngày + hiệu năng trong MVP, N tệp **khác hướng đi** | Mở rộng CR-004 / CR-008 A; không theo dõi thư mục (CR-013 vẫn khác hướng) |
| CR-019 | Trình sửa sơ đồ: kéo canvas, thanh trên cùng, chạy thử bản nháp không lưu, khung bước dễ hiểu (W22) | `PROPOSED` 09/12/2026; đã code, `IN_REVIEW` | Thêm chạy thử cho bản đang sửa (CR-005 giữ cho phiên bản đã lưu) |
| CR-020 | Tài khoản và quyền trên Cloudflare D1, vé ký số offline 7 ngày, PSH là launcher, phân quyền theo permission | `APPROVED` 12/12/2026 — bản 3 (D1 + Worker; cổng nhiều sản phẩm, một tài khoản chung, repo `portal-kit`) | Đã sửa `spec.md` §11.4 (theo vai trò → theo permission), đóng Q-017; ADR-015 sửa đổi 2; LIC-002…007 `IN_REVIEW` 14/12/2026, câu hỏi mở Q-20.19…Q-20.24 |
| ADR-015 | Vé ký số, Worker trên Cloudflare D1, danh mục, manifest của cổng (CR-020) | `Accepted` 12/12/2026 (owner) — sửa đổi 2 — D1 + Worker | [CR-020](change-requests/CR-020-offline-license-and-permissions.md) bản 3; mở PK-002b, PK-W1; mục "Quyết định khi làm LIC-002…007" (14/12/2026) chờ owner xác nhận |
| CR-031 | Lưu cấu hình acc-soft lên cloud (D1) và đồng bộ về máy khác bằng nút thủ công | `PROPOSED` 14/12/2026 — owner chọn: chỉ cấu hình, nút thủ công; chờ Q-31.1…Q-31.6 | Sửa CR-020 §1 mục 5 và Q-20.16; mở PK-W4, LIC-009 |
| CR-032 | Chuẩn hóa giao diện về mẫu shadcn/ui gốc; form dùng Field + React Hook Form + Zod (chỉ kiểm hình thức) | `APPROVED` 14/12/2026 — làm 4 đợt | Sửa CR-012 §2–3 (RHF + Zod, CLI shadcn), CR-023 §3.1 (Select) |
| CR-021 | Phiên sửa: cấu hình lưu tạm tại chỗ (`config_draft`), Hủy bỏ hết, chỉ sinh phiên bản cấu hình khi tạo phiên bản quy trình, sao lưu / khôi phục trong phiên, nhãn Tạo / Lưu | `PROPOSED` 10/12/2026; chờ trả lời Q-21.1…Q-21.5 | Migration 0015; mở rộng CR-007; không xóa lịch sử |
| CR-022 | Xem lần chạy (thật và thử) trên sơ đồ, khung kết quả kéo được, toàn màn hình; lời giải thích quy tắc; đề xuất bước Đối soát tự báo phép so không khớp | `PROPOSED` 10/12/2026; §3.1–3.4 đã code (§3.4 chủ dự án đồng ý làm 10/12, chờ golden test) | Thay CR-015 §3.2 (trang lần chạy có sơ đồ); mở rộng WF-104 khi duyệt §3.4 |
| CR-023 | Select thành combobox; chạy kiểu n8n không cần ô Gộp/Lưu, nút Lưu và "Luôn lưu khi chạy"; bước Lọc bảng, bước Kiểm tra ra bảng; bộ tiêu chí kéo thả, nâng giới hạn | `PROPOSED` 10/12/2026; §3.1 đã code | Thay CR-012/WF-119 (Select), CR-005/ADR-011 (ô Gộp/Lưu bắt buộc, chạy thật tự lưu), CR-014 (giới hạn, giao diện bộ tiêu chí) |
| CR-018 | Chốt phạm vi MVP: dữ liệu một tháng / một năm trong một tệp Excel mỗi nguồn | `PROPOSED` 09/12/2026; chủ dự án trả lời Q-1…Q-8 trừ Q-4 | Tách CR-016, chuyển CR-017 sang off-direction |
| CR-017 | Sao kê ngân hàng + mô hình gợi ý cách đọc (W20) | **Khác hướng đi** 09/12/2026 (CR-018), [off-direction](change-requests/off-direction/README.md) | Cần đổi phạm vi `spec.md` (Q-1), ADR-014 |

## 3. Việc còn mở trong hướng đi

| Việc | Còn lại | Chờ gì |
| --- | --- | --- |
| CR-014 · WF-124…128 | Đã code, `IN_REVIEW` | Chủ dự án thử ([`manual-test-WF-125.md`](testing/manual-test-WF-125.md)); Q-1…Q-5 có đề xuất, Q-5 cần xác nhận |
| CR-014 · WF-129 | Lịch sử chạy hiện các chỗ không xác định của bước dừng | Gộp vào WF-134 (CR-015) |
| CR-015 · WF-160…166, 135, 137 | Cấu trúc trang Quy trình (§5): danh sách, chi tiết 4 tab (WF-130, 131, 132, 136 `IN_REVIEW`) | §5.5 Q-1, Q-2 đã chốt 09/12/2026; WF-160, WF-166, WF-161, WF-162, WF-163 (+ WF-133), WF-164, WF-165 (+ WF-134), WF-167, WF-135, WF-137 `IN_REVIEW`; CR-015 chờ thử tay |
| CR-018 · WF-170…175, WF-146, WF-052, WF-060/062 | MVP: một tháng / một năm trong một tệp mỗi nguồn | Q-4 (mã lặp giữa hai ngày); G-2; tệp mẫu trả hàng |
| CR-012 · WF-117…122 | Đã code, `IN_REVIEW` | Chủ dự án thử trên app desktop; viết ADR-013 |
| CR-003 · WF-086 | Quản lý quy trình | Đã code, `IN_REVIEW` |
| CR-009 A · WF-106 | Nút Lưu không tạo phiên bản | Chủ dự án chọn A1 / A2 / A3 |
| WF-052 | Xuất Excel (`output.export_excel`), chống formula injection | Chưa xếp lịch |
| WF-060, WF-062 | Tệp trả hàng: nhập và so với báo cáo cuối ngày | Đã có tệp mẫu (G-1 đóng); chưa xếp lịch |
| WF-001 | Duyệt WF-SPEC-001 / ADR-011 (một phần) | G-5 (WF-Q1 đã có tệp) |

## 4. Đã bỏ hoặc khác hướng đi

**Đã bỏ / đã thay** (không làm nữa):

| Việc | Lý do |
| --- | --- |
| WF-049 Bỏ ba khu cũ | Đã làm qua WF-099, WF-100 |
| WF-080 Song song quy tắc cũ / mới | Quy tắc cũ đã gỡ khỏi quy trình (CR-005 Q-1) |
| WF-085 "Dùng bản này" | Thay bởi WF-095 (CR-005) |
| WF-108, WF-111, WF-112 | Giao diện CR-008 B / CR-010 thay bởi CR-014 (WF-125, WF-128) |
| WF-123 TanStack Query | Không làm (CR-012 Q-3 = A) |

**Khác hướng đi** (để riêng, mở lại cần quyết định): CR-017 / WF-150…157, CR-016 phần N tệp / WF-141…145, CR-013 / WF-050, WF-061 (RT01), CR-001, WF-081 / chạy thử quy trình, ADR-006…010, WF-044, Phase 6 → [`change-requests/off-direction/README.md`](change-requests/off-direction/README.md).

## 5. Tài liệu agent không được tự sửa — đề xuất cập nhật

Theo `AGENTS.md` §2, các file dưới đây cần chủ dự án sửa hoặc duyệt đề xuất:

| File | Lệch với hướng đi hiện tại |
| --- | --- |
| `AGENTS.md` §5 | Vòng đời Draft → Active, cấm chạy bản chưa duyệt; CR-005 đã bỏ duyệt (G-4) |
| `docs/adr/ADR-012-*.md` §5 | Cổng chạy theo bản duyệt / "Đang dùng" |
| `docs/adr/ADR-011-*.md` | Vẫn ghi Proposed (G-5) |
| ADR-013 | Chưa có file (CR-012) |
| `spec.md` | Còn mô tả hai trình đọc cố định và luồng nhập cũ (đã gỡ ở CR-005, CR-011) |
| `docs/workflow/audit-workflow-spec.md` WF-FR-015 | Còn "Dùng bản này" (CR-005 đã bỏ); chưa có mô tả bộ tiêu chí "Nếu – thì" (CR-014) |
| `plan.md` §15 | ADR-006…009 chỉ có tên; nên ghi "ngoài phạm vi hiện tại" |

## 6. Khoảng trống đã biết

Khi gặp lại, chỉ ghi mã (ví dụ "chờ G-1").

| Mã | Khoảng trống | Ảnh hưởng |
| --- | --- | --- |
| G-1 | ~~Chưa có tệp mẫu trả hàng (WF-Q1)~~ **Đóng**: tệp chuẩn 05/12/2026 | — |
| G-2 | Kế toán chưa xác nhận luật và golden data (DISC-008/009/011/012) | Chưa được tuyên bố production-ready; luật SALE là cấu hình của chủ dự án |
| G-3 | Chưa có tài khoản / vai trò (ADR-010) | WF-044, mọi thứ "theo account" |
| G-4 | `AGENTS.md` §5 (Draft → Active) lệch CR-005 (bỏ duyệt) | Chủ dự án cần sửa `AGENTS.md` nếu giữ lâu dài |
| G-5 | ADR-011 đã code nhưng file vẫn ghi Proposed | Chủ dự án duyệt hoặc ghi lý do |

**Đã chốt thì không hỏi lại.** Ghi trong bảng 2 là "còn hiệu lực" thì coi là quyết định, trừ khi chủ dự án mở lại.

## 7. Mẫu CR ngắn

```text
# CR-0xx — Tên
| Trạng thái | PROPOSED / APPROVED <ngày> → task |
| Thay thế   | CR / task bị thay (nếu có) |
1. Yêu cầu: 1–3 dòng, theo lời chủ dự án
2. Làm gì: gạch đầu dòng
3. Câu hỏi cần chốt: bảng Q / đề xuất / trả lời
4. Task: bảng ID / việc / nghiệm thu
Khoảng trống liên quan: G-x (không viết lại)
```

Khi một CR mới thay phần nào của CR cũ: thêm dòng "Hiện trạng" vào bảng đầu CR cũ và sửa bảng §2 ở đây.
