# SPECIFICATION --- PHẦN MỀM RÀ SOÁT HÓA ĐƠN KIOTVIET

  Thuộc tính      Giá trị
  --------------- ------------------------------------------------------
  Tên dự án       Phần mềm rà soát hóa đơn KiotViet
  Tên tài liệu    Software Requirements Specification
  Phiên bản       0.1.0
  Ngày tạo        04/12/2026
  Trạng thái      Draft --- Chờ xác nhận nghiệp vụ
  Phương pháp     Specification-Driven Development (SDD)
  Đối tượng đọc   Chủ dự án, kế toán, BA, Product Owner, Developer, QA

> **Quy ước trạng thái yêu cầu** - **Confirmed:** Đã được người dùng/chủ
> dự án xác định trong trao đổi. - **Proposed:** Đề xuất để thảo luận,
> chưa được kế toán xác nhận. - **Pending Confirmation:** Cần người có
> thẩm quyền nghiệp vụ xác nhận trước khi triển khai chính thức. - **Out
> of Scope:** Không thuộc phạm vi phiên bản hiện tại.

------------------------------------------------------------------------

# 1. Mục đích tài liệu

Tài liệu xác định yêu cầu nghiệp vụ và hành vi mong đợi của phần mềm rà
soát dữ liệu hóa đơn/bán hàng từ KiotViet. Đây là đầu vào cho quy trình
SDD:

1.  **Specify:** Xác định sản phẩm cần làm gì và tiêu chí nghiệm thu.
2.  **Plan:** Thiết kế kiến trúc và giải pháp kỹ thuật dựa trên đặc tả
    đã duyệt.
3.  **Tasks:** Phân rã giải pháp thành các công việc có thể triển khai
    và kiểm thử.
4.  **Implement & Verify:** Phát triển, kiểm thử và xác minh từng task
    dựa trên đặc tả.

Tài liệu này không quyết định trước công nghệ, framework, database hoặc
cách triển khai kỹ thuật. Các nội dung đó thuộc `plan.md`.

## 1.1. Mục tiêu

Phần mềm hỗ trợ kế toán/người vận hành:

-   Nhập báo cáo cuối ngày KiotViet và dữ liệu chi tiết hóa đơn được
    xuất từ KiotViet.
-   Kiểm tra tính nhất quán giữa số liệu tổng hợp và số liệu tính lại từ
    hóa đơn.
-   Phát hiện dấu hiệu bất thường về doanh thu, giảm giá, thanh toán,
    công nợ và phân loại đơn.
-   Hiển thị chênh lệch, mức độ ảnh hưởng, dữ liệu liên quan và lý do
    cảnh báo.
-   Hỗ trợ người dùng xác minh, ghi nhận kết quả xử lý và chạy rà soát
    lại.
-   Lưu lịch sử các lần nhập và rà soát để truy vết.

## 1.2. Nguyên tắc sản phẩm

1.  Công cụ hỗ trợ rà soát, không thay thế quyết định nghiệp vụ của kế
    toán.
2.  Không tự động sửa dữ liệu trên KiotViet trong MVP.
3.  Không kết luận vượt quá bằng chứng có trong file đầu vào.
4.  Không tự suy diễn quy tắc kế toán khi chưa được xác nhận.
5.  Người dùng nghiệp vụ có thể cấu hình nội dung được hệ thống cho phép
    mà không cần viết code.
6.  Mọi kết quả phải truy ngược được về dữ liệu đầu vào, quy tắc và
    phiên bản cấu hình.
7.  Dữ liệu giao dịch và thông tin cá nhân phải được xử lý theo nguyên
    tắc tối thiểu cần thiết.

# 2. Bối cảnh và vấn đề

## 2.1. Bối cảnh

Dữ liệu bán hàng được quản lý trên KiotViet. Người dùng xuất báo
cáo/danh sách dữ liệu ra Excel để kiểm tra. Rà soát thủ công có các hạn
chế:

-   Phải kiểm tra nhiều dòng dữ liệu và nhiều chỉ tiêu.
-   Khó phát hiện chênh lệch khi số lượng hóa đơn lớn.
-   Khó kiểm tra tính nhất quán giữa báo cáo tổng hợp và dữ liệu hóa đơn
    chi tiết.
-   Giảm giá, sản phẩm SALE, thanh toán nhiều phương thức và công nợ cần
    kiểm tra theo nhiều điều kiện.
-   Khó lưu lịch sử kiểm tra và kết quả xử lý nhất quán.

## 2.2. Nguồn dữ liệu MVP

MVP sử dụng hai nhóm file Excel xuất từ KiotViet:

  -----------------------------------------------------------------------
  Mã nguồn                Nguồn                   Vai trò
  ----------------------- ----------------------- -----------------------
  SRC-01                  Báo cáo cuối ngày       Nguồn số liệu tổng hợp
                          KiotViet                để đối chiếu

  SRC-02                  Danh sách/chi tiết hóa  Nguồn chi tiết để tính
                          đơn KiotViet            toán và kiểm tra
  -----------------------------------------------------------------------

Tên báo cáo, tên cột, cấu trúc sheet, định nghĩa chỉ tiêu và quan hệ
giữa các file phải được xác minh bằng file mẫu thực tế.

**Không mặc định** một dòng trong file chi tiết tương ứng với một hóa
đơn. File có thể có nhiều dòng sản phẩm cho một hóa đơn hoặc cấu trúc
khác; phải xác minh trước khi chốt quy tắc tổng hợp.

## 2.3. Nguồn dữ liệu mở rộng

Sao kê ngân hàng được giữ trong định hướng mở rộng, không phải nguồn đối
chiếu chính của MVP. Các nguồn có thể xem xét sau:

-   Sao kê ngân hàng.
-   Dữ liệu ví điện tử.
-   Dữ liệu COD/đơn vị vận chuyển.
-   Dữ liệu API KiotViet hoặc hệ thống bán hàng khác.
-   Sổ quỹ, biên bản kết ca hoặc nguồn xác nhận tiền mặt thực thu.

# 3. Mục tiêu và chỉ số

## 3.1. Mục tiêu nghiệp vụ

  -----------------------------------------------------------------------
  ID                      Mục tiêu                Kết quả mong đợi
  ----------------------- ----------------------- -----------------------
  OBJ-01                  Đối chiếu báo cáo cuối  Nhận diện chỉ tiêu tổng
                          ngày với hóa đơn chi    hợp không khớp
                          tiết                    

  OBJ-02                  Rà soát giảm giá và     Phát hiện trường hợp
                          khuyến mại              cần kế toán kiểm tra

  OBJ-03                  Rà soát thanh toán và   Phát hiện số liệu không
                          công nợ                 nhất quán

  OBJ-04                  Rà soát đơn trả         Phát hiện dấu hiệu sai
                          nhanh/trả chậm          chính sách thanh toán

  OBJ-05                  Hỗ trợ xử lý cảnh báo   Kế toán xác minh và ghi
                                                  nhận kết quả

  OBJ-06                  Truy vết lịch sử        Xác định file, kỳ, cấu
                                                  hình và rule tạo kết
                                                  quả
  -----------------------------------------------------------------------

## 3.2. KPI

Ngưỡng mục tiêu cụ thể cần được xác định sau khi có dữ liệu mẫu và
baseline.

  -----------------------------------------------------------------------
  KPI                     Cách đo                 Trạng thái
  ----------------------- ----------------------- -----------------------
  Tỷ lệ file hợp lệ nhập  File nhập thành công /  Pending Confirmation
  thành công              tổng file hợp lệ thử    
                          nghiệm                  

  Tỷ lệ phát hiện đúng    Cảnh báo đúng / tổng    Pending Confirmation
                          trường hợp cần cảnh báo 
                          đã gán nhãn             

  Tỷ lệ cảnh báo sai      Cảnh báo không có vấn   Pending Confirmation
                          đề / tổng cảnh báo đã   
                          xác minh                

  Thời gian xử lý một kỳ  Từ lúc nhập file đến    Pending Confirmation
                          khi có kết quả          

  Tỷ lệ kết quả truy vết  Kết quả có nguồn và     Proposed
  đầy đủ                  phiên bản rule / tổng   
                          kết quả                 
  -----------------------------------------------------------------------

Không đặt mục tiêu định lượng khi chưa có baseline và bộ dữ liệu kiểm
thử được kế toán xác nhận.

# 4. Đối tượng sử dụng

  -----------------------------------------------------------------------
  Vai trò                 Mô tả                   Nhu cầu
  ----------------------- ----------------------- -----------------------
  Kế toán/người rà soát   Người dùng chính, không Nhập file, xem cảnh
                          yêu cầu kiến thức kỹ    báo, xác minh, xuất kết
                          thuật                   quả

  Quản lý kế toán/chủ cửa Theo dõi kết quả và phê Xem tổng quan, kiểm tra
  hàng                    duyệt cách xử lý        vấn đề quan trọng

  Người quản trị nghiệp   Quản lý cấu hình được   Cấu hình mapping,
  vụ                      phép thay đổi           ngưỡng và rule có sẵn

  Developer/Technical     Phát triển nền tảng mở  Xây adapter, node,
  Admin                   rộng                    extension và workflow
                                                  nâng cao
  -----------------------------------------------------------------------

## 4.1. Nguyên tắc quyền

-   Người rà soát không mặc nhiên được thay đổi cấu hình nghiệp vụ.
-   Người cấu hình nghiệp vụ chỉ được chỉnh sửa cấu hình được hệ thống
    hỗ trợ.
-   Quyền quản trị kỹ thuật không đồng nghĩa quyền phê duyệt nghiệp vụ.
-   Hành động quan trọng như thay đổi cấu hình, chạy rà soát, xác nhận
    cảnh báo và xuất báo cáo cần có thông tin truy vết.
-   Ma trận quyền chi tiết sẽ được xác định trong `plan.md` theo mô hình
    vận hành thực tế.

# 5. Phạm vi sản phẩm

## 5.1. In Scope --- MVP

  -----------------------------------------------------------------------
  ID                      Nhóm                    Phạm vi
  ----------------------- ----------------------- -----------------------
  SCOPE-01                Import                  Nhập báo cáo cuối ngày
                                                  KiotViet từ Excel

  SCOPE-02                Import                  Nhập danh sách/chi tiết
                                                  hóa đơn KiotViet từ
                                                  Excel

  SCOPE-03                Data validation         Kiểm tra định dạng,
                                                  sheet, header, cột và
                                                  dữ liệu bắt buộc

  SCOPE-04                Mapping                 Ánh xạ cột file nguồn
                                                  sang trường chuẩn

  SCOPE-05                Normalization           Chuẩn hóa dữ liệu theo
                                                  cấu hình được hỗ trợ

  SCOPE-06                Reconciliation          Đối chiếu chỉ tiêu tổng
                                                  hợp với số liệu tính từ
                                                  hóa đơn

  SCOPE-07                Discount audit          Rà soát giảm giá, SALE
                                                  và điều kiện khuyến mại
                                                  được xác nhận

  SCOPE-08                Payment audit           Rà soát thanh toán và
                                                  công nợ theo dữ liệu
                                                  KiotViet

  SCOPE-09                Order classification    Rà soát đơn trả
                                                  nhanh/trả chậm theo quy
                                                  tắc được xác nhận

  SCOPE-10                Review                  Hiển thị, lọc, xác minh
                                                  và ghi nhận trạng thái
                                                  cảnh báo

  SCOPE-11                Export                  Xuất kết quả rà soát ra
                                                  Excel

  SCOPE-12                History                 Lưu lịch sử phiên nhập
                                                  và rà soát

  SCOPE-13                Configuration           Cấu hình nghiệp vụ qua
                                                  giao diện, trong giới
                                                  hạn hệ thống hỗ trợ
  -----------------------------------------------------------------------

## 5.2. Out of Scope --- MVP

  -----------------------------------------------------------------------
  ID                      Nội dung                Lý do
  ----------------------- ----------------------- -----------------------
  OOS-01                  Tự động sửa hóa đơn/dữ  MVP chỉ phát hiện và hỗ
                          liệu trên KiotViet      trợ rà soát

  OOS-02                  Đối chiếu chuyển khoản  Module mở rộng
                          thực nhận với sao kê    
                          ngân hàng               

  OOS-03                  Đối chiếu ví điện tử    Nguồn dữ liệu mở rộng

  OOS-04                  Đối chiếu COD với đơn   Nguồn dữ liệu mở rộng
                          vị vận chuyển           

  OOS-05                  Xác minh tiền mặt thực  Cần sổ quỹ/biên bản kết
                          thu                     ca

  OOS-06                  OCR và đối chiếu bill   Không thuộc nguồn dữ
                          giấy                    liệu MVP

  OOS-07                  Tự động kết luận gian   Dữ liệu hiện tại không
                          lận hoặc quy trách      đủ cơ sở
                          nhiệm cá nhân           

  OOS-08                  Cho người dùng nghiệp   Không phù hợp
                          vụ viết và chạy code    Configurable
                          tùy ý                   Application

  OOS-09                  Đưa Extension Runtime   Chỉ production sau khi
                          vào production ngay     hoàn thiện và nghiệm
                                                  thu

  OOS-10                  Bắt buộc kết nối        MVP dựa trên file Excel
                          KiotViet API            
  -----------------------------------------------------------------------

# 6. Định hướng sản phẩm Hybrid Audit Platform

## 6.1. Configurable Application

Đây là ứng dụng production trước mắt, hướng đến kế toán và người dùng
nghiệp vụ không chuyên kỹ thuật.

Yêu cầu:

-   Cấu hình nguồn dữ liệu và mapping bằng giao diện.
-   Cấu hình quy tắc chuẩn hóa được hỗ trợ.
-   Cấu hình rule, formula và điều kiện đối chiếu thông qua builder có
    kiểm soát.
-   Không yêu cầu người dùng viết code.
-   Không cho phép thực thi mã tùy ý.
-   Có validation, xem trước và xác nhận cấu hình trước khi sử dụng.
-   Có versioning và lịch sử thay đổi cấu hình.

## 6.2. Extensible Audit Platform

Nền tảng dành cho developer, phát triển song song nhưng không thay thế
Configurable Application trong giai đoạn đầu.

Định hướng chức năng:

-   Workflow Builder dạng kéo thả.
-   Transformation Pipeline.
-   Adapter/Connector Extension.
-   Custom Node và Extension Runtime.
-   Workflow orchestration.
-   Mở rộng logic xử lý dữ liệu và nghiệp vụ.

Nền tảng chỉ được đưa vào production sau khi hoàn thiện, kiểm thử, đáp
ứng yêu cầu bảo mật, tương thích cấu hình và quy trình chuyển đổi.

## 6.3. Dynamic ở dữ liệu và nghiệp vụ

  Nhóm                     Nội dung
  ------------------------ -----------------------------------------
  Dynamic Data             Import, Schema, Mapping, Normalization
  Dynamic Business Logic   Rule, Formula, Reconciliation, Workflow

Configurable Application cung cấp builder có giới hạn, an toàn cho
nghiệp vụ. Extensible Audit Platform cung cấp khả năng mở rộng chuyên
sâu cho developer.

## 6.4. Canonical Configuration Model và đồng bộ

Hai nền tảng cần dùng chung một mô hình cấu hình chuẩn.

Mô hình cần biểu diễn được:

-   Source Definition.
-   Schema Definition.
-   Field Mapping.
-   Normalization Definition.
-   Formula Definition.
-   Rule Definition.
-   Reconciliation Definition.
-   Workflow Definition.
-   Version và dependency metadata.

Nguyên tắc đồng bộ:

-   Cấu hình có định danh và phiên bản.
-   Configurable Application là nguồn quản lý cấu hình production trong
    giai đoạn đầu.
-   Extensible Audit Platform có thể tiếp nhận package cấu hình để kiểm
    tra tương thích và thử nghiệm.
-   Đồng bộ phải có validation, versioning, dependency metadata, audit
    trail và rollback.
-   Không mặc định đồng bộ dữ liệu giao dịch thật cùng cấu hình.
-   Không âm thầm bỏ qua thành phần cấu hình không tương thích.
-   Cơ chế ban đầu dự kiến một chiều từ Configurable Application sang
    Extensible Audit Platform.
-   Chiều đồng bộ ngược và quy trình chuyển quyền quản lý cấu hình phải
    được đặc tả riêng.

# 7. Quy trình nghiệp vụ tổng thể

## 7.1. Luồng chính

1.  Người dùng tạo phiên rà soát.
2.  Chọn kỳ rà soát và nhập file báo cáo cuối ngày.
3.  Nhập file danh sách/chi tiết hóa đơn tương ứng.
4.  Hệ thống kiểm tra file, sheet, header, cấu trúc và dữ liệu bắt buộc.
5.  Áp dụng mapping và chuẩn hóa theo cấu hình.
6.  Hiển thị kết quả kiểm tra dữ liệu đầu vào.
7.  Người dùng xác nhận dữ liệu đủ điều kiện.
8.  Hệ thống tính toán chỉ tiêu từ dữ liệu hóa đơn.
9.  Hệ thống đối chiếu với báo cáo cuối ngày.
10. Hệ thống thực hiện kiểm tra giảm giá, thanh toán/công nợ và phân
    loại đơn.
11. Hệ thống tạo kết quả và cảnh báo.
12. Người dùng xem chi tiết, xác minh và ghi nhận kết quả.
13. Người dùng xuất báo cáo.
14. Nếu dữ liệu được điều chỉnh trên KiotViet, người dùng nhập file mới
    và tạo phiên rà soát mới.

## 7.2. Luồng ngoại lệ

-   File sai định dạng/không đọc được: từ chối nhập và hiển thị lý do.
-   Thiếu cột bắt buộc: yêu cầu mapping lại hoặc bổ sung dữ liệu.
-   Không xác định được kỳ: yêu cầu chọn hoặc xác nhận.
-   Hai file không cùng kỳ: cảnh báo và không tự động kết luận đối
    chiếu.
-   Dữ liệu trùng hoặc nhiều dòng cho cùng hóa đơn: áp dụng quy tắc nhận
    diện trùng đã xác nhận; nếu chưa rõ thì đánh dấu cần xử lý.
-   Thiếu dữ liệu để tính: ghi nhận "Không đủ dữ liệu", không tự coi là
    0.
-   Hai chỉ tiêu không cùng định nghĩa: không so sánh.
-   Cấu hình không hợp lệ: không cho chạy.
-   Phiên xử lý thất bại: lưu lỗi để truy vết, không hiển thị như phiên
    hoàn tất.

# 8. Yêu cầu chức năng

## 8.1. Quản lý phiên rà soát

### FR-SESSION-001 --- Tạo phiên rà soát

-   Người dùng tạo phiên mới.
-   Phiên có tên/mã nhận diện, kỳ rà soát và thời điểm tạo.
-   Phiên liên kết với file đầu vào và phiên bản cấu hình.

**Acceptance Criteria** - AC-SESSION-001.1: Tạo được phiên mới. -
AC-SESSION-001.2: Không thể chạy khi thiếu nguồn dữ liệu bắt buộc. -
AC-SESSION-001.3: Mỗi phiên có định danh duy nhất. - AC-SESSION-001.4:
Xem lại được thông tin phiên đã tạo.

Trạng thái: Proposed --- cần xác nhận cách xác định kỳ và đặt tên phiên.

## 8.2. Nhập file và kiểm tra dữ liệu

### FR-IMPORT-001 --- Nhập báo cáo cuối ngày

-   Cho phép chọn file Excel báo cáo cuối ngày KiotViet.
-   Đọc workbook và hiển thị sheet/cột nhận diện được.
-   Ghi nhận tên file, thời điểm nhập và thông tin nguồn.

### FR-IMPORT-002 --- Nhập chi tiết hóa đơn

-   Cho phép chọn file Excel danh sách/chi tiết hóa đơn KiotViet.
-   Nhận diện cấu trúc file và hiển thị dữ liệu xem trước.
-   Hỗ trợ trường hợp một hóa đơn có nhiều dòng sản phẩm nếu file thực
    tế có cấu trúc này.

### FR-IMPORT-003 --- Kiểm tra hợp lệ

Kiểm tra tối thiểu:

-   File đọc được và thuộc định dạng hỗ trợ.
-   Có sheet dữ liệu.
-   Có header hoặc cấu hình header hợp lệ.
-   Cột bắt buộc đã được ánh xạ.
-   Kiểu dữ liệu chuyển đổi được.
-   Dòng trống, dữ liệu thiếu và dữ liệu sai định dạng.
-   Bản ghi trùng theo khóa đã xác nhận.

**Acceptance Criteria** - AC-IMPORT-001: File hợp lệ được đọc và hiển
thị xem trước. - AC-IMPORT-002: File không hợp lệ bị từ chối với nguyên
nhân. - AC-IMPORT-003: Không tự gán 0 cho trường thiếu nếu làm sai ý
nghĩa nghiệp vụ. - AC-IMPORT-004: Người dùng biết sheet/cột/dòng có
lỗi. - AC-IMPORT-005: File gốc không bị chỉnh sửa.

Trạng thái: Proposed --- định dạng Excel, dung lượng và loại workbook
cần hỗ trợ sẽ được chốt sau.

## 8.3. Mapping và chuẩn hóa

### FR-MAP-001 --- Mapping cột

-   Ánh xạ cột file nguồn sang trường dữ liệu chuẩn.
-   Lưu mapping thành cấu hình để tái sử dụng.
-   Hiển thị trường bắt buộc chưa được ánh xạ.
-   Không mặc định hai cột cùng tên có cùng ý nghĩa nghiệp vụ.

### FR-NORM-001 --- Chuẩn hóa dữ liệu

Các nhóm có thể cần chuẩn hóa:

-   Ngày giờ và múi giờ.
-   Số tiền và dấu phân cách thập phân.
-   Mã hóa đơn/mã sản phẩm.
-   Phương thức thanh toán.
-   Trạng thái hóa đơn.
-   Giá trị rỗng và dữ liệu không hợp lệ.
-   Văn bản dùng để nhận diện ghi chú hoặc nhãn SALE.

**Acceptance Criteria** - AC-MAP-001: Mapping bắt buộc hoàn tất trước
khi chạy rule phụ thuộc trường đó. - AC-MAP-002: Người dùng xem được dữ
liệu sau chuẩn hóa. - AC-MAP-003: Mapping được lưu và có phiên bản. -
AC-MAP-004: Thay đổi mapping không làm thay đổi file gốc.

## 8.4. Đối chiếu báo cáo cuối ngày và hóa đơn chi tiết

Mục tiêu là so sánh chỉ tiêu trong báo cáo tổng hợp với chỉ tiêu tính
lại từ dữ liệu hóa đơn.

### Nhóm quy tắc BC

  -----------------------------------------------------------------------
  ID                Nội dung kiểm tra Điều kiện phát    Trạng thái
                                      hiện dự kiến      
  ----------------- ----------------- ----------------- -----------------
  BC01              Tổng số hóa đơn   Số hóa đơn tính   Proposed
                                      từ chi tiết khác  
                                      báo cáo           

  BC02              Tổng doanh thu    Tổng doanh thu    Proposed
                                      tính từ chi tiết  
                                      khác báo cáo      

  BC03              Tổng giảm giá     Tổng giảm giá     Proposed
                                      tính từ chi tiết  
                                      khác báo cáo      

  BC04              Tổng tiền khách   Tổng tiền phải    Proposed
                    cần trả           trả tính lại khác 
                                      báo cáo           

  BC05              Tổng tiền đã      Tổng thanh toán   Proposed
                    thanh toán        ghi nhận khác báo 
                                      cáo               

  BC06              Tổng công nợ      Tổng công nợ tính Proposed
                                      lại khác báo cáo  

  BC07              Tổng theo phương  Tổng từng phương  Pending
                    thức thanh toán   thức khác báo cáo Confirmation

  BC08              Số lượng giao     Số giao dịch tính Pending
                    dịch              từ chi tiết khác  Confirmation
                                      báo cáo           

  BC09              Hóa đơn ngoài kỳ  Có hóa đơn không  Proposed
                    báo cáo           thuộc kỳ đang đối 
                                      chiếu             
  -----------------------------------------------------------------------

### Nguyên tắc đối chiếu

1.  Chỉ so sánh chỉ tiêu có cùng định nghĩa nghiệp vụ.
2.  Xác định báo cáo và chi tiết có cùng cơ sở tính.
3.  Không cộng trùng hóa đơn do file chi tiết có nhiều dòng sản phẩm.
4.  Hóa đơn hủy, trả hàng, hoàn tiền, thay thế hoặc điều chỉnh phải được
    xử lý theo định nghĩa kế toán xác nhận.
5.  Thiếu dữ liệu hoặc không đủ căn cứ thì ghi "Không đủ dữ liệu" hoặc
    "Không áp dụng".
6.  Hiển thị giá trị báo cáo, giá trị tính lại và chênh lệch.
7.  Sai lệch tổng hợp không tự động chứng minh hóa đơn cụ thể nào gây ra
    sai lệch.

**Acceptance Criteria** - AC-BC-001: Tính được chỉ tiêu có đủ dữ liệu và
định nghĩa. - AC-BC-002: Hiển thị giá trị báo cáo, giá trị tính lại và
chênh lệch. - AC-BC-003: Không cộng trùng hóa đơn nhiều dòng. -
AC-BC-004: Không so sánh chỉ tiêu không tương đương. - AC-BC-005: Không
tự chỉ định hóa đơn gây sai lệch tổng hợp nếu không có bằng chứng.

## 8.5. Rà soát giảm giá và khuyến mại

### Nhóm quy tắc DG

  -----------------------------------------------------------------------
  ID                Nội dung kiểm tra Điều kiện phát    Trạng thái
                                      hiện dự kiến      
  ----------------- ----------------- ----------------- -----------------
  DG01              Giảm giá dòng và  Có cả hai loại    Proposed
                    giảm giá hóa đơn  giảm giá trên     
                    cùng lúc          cùng giao dịch    

  DG02              Sản phẩm SALE vẫn Nhận diện sản     Proposed
                    có giảm giá tổng  phẩm SALE và có   
                                      giảm giá cấp hóa  
                                      đơn               

  DG03              Sản phẩm SALE     Có nhãn SALE      Proposed
                    không có giảm giá nhưng không thể   
                    dòng              hiện giảm giá     
                                      dòng, trừ khi giá 
                                      bán đã là giá     
                                      SALE              

  DG04              Mức giảm khác     Mức giảm không    Pending
                    chính sách khuyến khớp bảng chuẩn   Confirmation
                    mại               cấu hình          

  DG05              Thành tiền không  Thành tiền dòng   Proposed
                    khớp công thức    hoặc khách cần    
                                      trả không khớp    
                                      phép tính đã xác  
                                      nhận              
  -----------------------------------------------------------------------

### Nhận diện SALE

Định hướng nhận diện bằng danh sách từ khóa cấu hình, không phân biệt
hoa/thường.

Ví dụ `SALE`; các nhãn khác do người quản trị nghiệp vụ cấu hình.

Yêu cầu: - Không nhận diện chuỗi dài có ký tự liền kề làm thay đổi từ;
ví dụ không mặc định nhận diện `Salem` là `SALE`. - Xác định phạm vi tìm
kiếm: tên sản phẩm, SKU, danh mục, tag hay ghi chú. - Không kết luận sản
phẩm phải giảm giá nếu giá bán đã là giá SALE và không có trường giá gốc
để so sánh.

### Công thức dự kiến --- Pending Confirmation

-   Thành tiền dòng = Số lượng × (Đơn giá − Giảm giá đơn vị).
-   Khách cần trả = Tổng thành tiền − Giảm giá hóa đơn + Thu khác.

Cần xác nhận: - Giảm giá theo đơn vị hay cả dòng. - Đơn giá trước hay
sau khuyến mại. - Thuế, phí giao hàng và phụ thu tính ở đâu. - Chiết
khấu có được phân bổ xuống dòng sản phẩm không. - Cách làm tròn số.

**Acceptance Criteria** - AC-DG-001: Cấu hình được danh sách từ khóa
SALE. - AC-DG-002: Nhận diện không phân biệt hoa/thường theo cấu hình. -
AC-DG-003: Không kết luận sai khi thiếu giá gốc hoặc thông tin khuyến
mại. - AC-DG-004: Cảnh báo hiển thị trường dữ liệu và lý do. -
AC-DG-005: Chỉ kích hoạt công thức sau khi định nghĩa trường và cách
tính được xác nhận.

## 8.6. Rà soát thanh toán và công nợ

### Nhóm quy tắc TC

  -----------------------------------------------------------------------
  ID                Nội dung kiểm tra Điều kiện phát    Trạng thái
                                      hiện dự kiến      
  ----------------- ----------------- ----------------- -----------------
  TC01              Tổng phương thức  Tiền mặt + chuyển Proposed
                    thanh toán không  khoản + thẻ +     
                    khớp đã trả       ví + phương thức  
                                      khác khác tổng đã 
                                      trả               

  TC02              Đã trả cộng còn   Tổng đã trả + còn Proposed
                    nợ không bằng     nợ khác số tiền   
                    khách cần trả     cần trả           

  TC03              Dữ liệu thanh     Thiếu trường bắt  Proposed
                    toán thiếu/mâu    buộc hoặc các     
                    thuẫn             trường xung đột   

  TC04              Phương thức thanh Phương thức ghi   Pending
                    toán có dấu hiệu  nhận không phù    Confirmation
                    sai               hợp căn cứ xác    
                                      minh              

  TC05              Thanh toán vượt   Tổng đã trả lớn   Proposed
                    mức               hơn số tiền cần   
                                      trả, ngoài trường 
                                      hợp hợp lệ        

  TC06              Trạng thái công   Trạng thái công   Proposed
                    nợ không nhất     nợ khác số tiền   
                    quán              còn nợ            

  TC07              Công nợ quá hạn   Tuổi nợ vượt      Pending
                                      ngưỡng cấu hình   Confirmation

  TC08              Đơn trả chậm còn  Đơn trả chậm có   Pending
                    nợ quá hạn        số dư quá hạn     Confirmation
                                      theo chính sách   
  -----------------------------------------------------------------------

### Công thức dự kiến

-   Còn nợ = Khách cần trả − Khách đã thanh toán.
-   Tổng đã thanh toán = Tổng các phương thức thanh toán được ghi nhận.

Cần xử lý riêng hoàn tiền, thanh toán nhiều lần, tiền đặt cọc, tiền
thừa, điều chỉnh và giao dịch hủy.

### Giới hạn xác minh

MVP chỉ kiểm tra tính nhất quán dữ liệu được ghi nhận trên KiotViet.

-   Không xác nhận chuyển khoản đã thực sự vào ngân hàng nếu không có
    sao kê hoặc nguồn độc lập.
-   Chỉ kiểm tra tính nhất quán tiền mặt trên KiotViet; xác minh tiền
    thực thu cần sổ quỹ, biên bản kết ca hoặc chứng từ phù hợp.

**Acceptance Criteria** - AC-TC-001: Tính được số còn nợ khi đủ dữ
liệu. - AC-TC-002: Phát hiện chênh lệch giữa các phương thức và tổng đã
thanh toán. - AC-TC-003: Không coi thanh toán được ghi nhận là tiền đã
thực nhận. - AC-TC-004: Không kết luận sai phương thức thanh toán nếu
thiếu chứng cứ. - AC-TC-005: Ngưỡng quá hạn có cấu hình và được xác
nhận.

## 8.7. Phân loại đơn trả nhanh/trả chậm

### Định nghĩa dự kiến

-   **Đơn trả nhanh:** Đơn mà khách phải thanh toán tại thời điểm
    mua/giao dịch theo chính sách cửa hàng; không được còn nợ nếu chính
    sách xác định như vậy.
-   **Đơn trả chậm:** Đơn được phép thanh toán sau theo chính sách công
    nợ, giao hàng hoặc COD.

Định nghĩa chính thức phải do kế toán/chủ cửa hàng xác nhận.

### Nhóm quy tắc TN và CH

  -----------------------------------------------------------------------
  ID                Nội dung kiểm tra Điều kiện dự kiến Trạng thái
  ----------------- ----------------- ----------------- -----------------
  TN01              Đơn trả nhanh còn Đơn được xác định Proposed
                    nợ                trả nhanh nhưng   
                                      còn số dư         

  TN02              Đơn trả nhanh thu Số tiền ghi nhận  Proposed
                    thừa              lớn hơn số cần    
                                      trả và không có   
                                      giải thích hợp lệ 

  CH01              Không xác định    Không đủ dữ liệu  Proposed
                    loại đơn          phân loại trả     
                                      nhanh/trả chậm    
  -----------------------------------------------------------------------

### Thứ tự xác định loại đơn dự kiến

1.  Người dùng gán hoặc xác nhận thủ công.
2.  Trường giao hàng/COD nếu có định nghĩa rõ.
3.  Kênh bán hàng.
4.  Ghi chú hoặc quy tắc cấu hình.
5.  Nếu vẫn không xác định được, đưa vào CH01.

Không đoán loại đơn khi dữ liệu không đủ.

**Acceptance Criteria** - AC-TN-001: Xem được lý do hệ thống phân loại
đơn. - AC-TN-002: Người có quyền có thể xác nhận hoặc điều chỉnh phân
loại. - AC-TN-003: Đơn không đủ thông tin được đưa vào nhóm chưa xác
định. - AC-TN-004: TN01 chỉ chạy khi định nghĩa và chính sách trả nhanh
đã được xác nhận.

## 8.8. Quản lý cảnh báo và xác minh

### FR-REVIEW-001 --- Danh sách cảnh báo

Mỗi cảnh báo thể hiện tối thiểu:

-   Mã cảnh báo và nhóm kiểm tra.
-   Kỳ rà soát.
-   Đối tượng/dữ liệu liên quan nếu xác định được.
-   Giá trị kỳ vọng/giá trị đối chiếu.
-   Giá trị thực tế/tính lại.
-   Chênh lệch.
-   Lý do phát sinh.
-   Mức độ ưu tiên nếu đã cấu hình.
-   Trạng thái xử lý.

### FR-REVIEW-002 --- Trạng thái xử lý

Trạng thái dự kiến: - Mới phát hiện. - Đang xác minh. - Xác nhận có sai
lệch. - Không phải sai lệch/hợp lệ. - Chờ bổ sung dữ liệu. - Đã xử lý.

Tên trạng thái và quyền chuyển trạng thái cần xác nhận.

### FR-REVIEW-003 --- Ghi chú

Người dùng có thể ghi chú lý do xác minh và kết quả xử lý.

### FR-REVIEW-004 --- Rà soát lại

Sau khi kế toán điều chỉnh trên KiotViet, người dùng nhập file mới và
tạo phiên rà soát mới. Phiên mới không ghi đè lịch sử cũ.

**Acceptance Criteria** - AC-REVIEW-001: Mỗi cảnh báo có lý do rõ
ràng. - AC-REVIEW-002: Lọc cảnh báo theo nhóm và trạng thái. -
AC-REVIEW-003: Ghi nhận kết quả xác minh. - AC-REVIEW-004: Lưu lịch sử
xử lý. - AC-REVIEW-005: Phiên mới không xóa lịch sử phiên trước.

## 8.9. Xuất báo cáo

### FR-EXPORT-001

Cho phép xuất kết quả rà soát ra Excel.

Cấu trúc đề xuất: 1. Tổng quan kết quả. 2. Đối chiếu báo cáo cuối ngày.
3. Cảnh báo giảm giá/khuyến mại. 4. Cảnh báo thanh toán/công nợ. 5. Cảnh
báo phân loại đơn. 6. Dữ liệu chưa đủ điều kiện kết luận. 7. Lịch sử xác
minh (nếu có).

Mỗi dòng kết quả có mã rule, kỳ rà soát, đối tượng liên quan, giá trị so
sánh, chênh lệch, lý do và trạng thái xử lý khi có dữ liệu.

**Acceptance Criteria** - AC-EXPORT-001: Xuất được kết quả phiên đã hoàn
tất. - AC-EXPORT-002: File mở được bằng phần mềm bảng tính phổ biến. -
AC-EXPORT-003: Nội dung xuất khớp kết quả tại thời điểm xuất. -
AC-EXPORT-004: Dữ liệu văn bản không bị diễn giải thành công thức ngoài
ý muốn.

# 9. Trạng thái kiểm tra và truy vết

## 9.1. Trạng thái kiểm tra

  Trạng thái          Ý nghĩa
  ------------------- --------------------------------------------------------
  Pass                Đã kiểm tra và không phát hiện sai lệch theo rule
  Warning             Có dấu hiệu cần người dùng xác minh
  Failed              Không thể thực hiện do lỗi hoặc điều kiện không hợp lệ
  Insufficient Data   Thiếu dữ liệu để kết luận
  Not Applicable      Quy tắc không áp dụng
  Pending Review      Đang chờ người dùng xác minh

Không trộn lẫn "dữ liệu sai", "thiếu dữ liệu" và "lỗi hệ thống" trong
cùng một trạng thái.

## 9.2. Mức độ cảnh báo

Có thể cấu hình Critical/High/Medium/Low, nhưng không tự gán mức rủi ro
tài chính khi chưa có tiêu chí nghiệp vụ. Mức độ ưu tiên ban đầu là
Proposed.

## 9.3. Truy vết

Mỗi kết quả cần truy vết được:

-   Phiên rà soát.
-   File nguồn và thông tin nhập.
-   Sheet/dòng hoặc khóa bản ghi liên quan khi có thể.
-   Mapping và normalization version.
-   Rule/formula version.
-   Thời điểm chạy.
-   Phiên bản phần mềm/engine phù hợp.
-   Người/tác nhân thực hiện.
-   Kết quả xác minh của người dùng.

# 10. Yêu cầu cấu hình nghiệp vụ

## 10.1. Nhóm cấu hình

Configurable Application cho phép cấu hình có kiểm soát:

-   Nguồn dữ liệu và profile file.
-   Sheet/header/field mapping.
-   Chuẩn hóa dữ liệu.
-   Danh sách phương thức thanh toán.
-   Từ khóa nhận diện SALE.
-   Công thức được hệ thống hỗ trợ.
-   Rule và ngưỡng đối chiếu.
-   Cấu hình kỳ rà soát.
-   Workflow nghiệp vụ được hệ thống hỗ trợ.

## 10.2. An toàn cấu hình

-   Validate trước khi lưu hoặc kích hoạt.
-   Phiên rà soát cố định phiên bản cấu hình đã sử dụng.
-   Thay đổi cấu hình không âm thầm thay đổi kết quả lịch sử.
-   Có thể xem lại và quay về phiên bản trước.
-   Không thực thi code tùy ý trong Configurable Application.
-   Có xem trước hoặc kiểm thử cấu hình trước khi áp dụng production.

## 10.3. Canonical Configuration Model

Mô hình cấu hình chuẩn cần biểu diễn được Source, Schema, Mapping,
Normalization, Formula, Rule, Reconciliation, Workflow, Version và
Dependency Metadata.

Cấu trúc dữ liệu, format serialization và compatibility policy thuộc
`plan.md`.

# 11. Yêu cầu phi chức năng

Các nội dung dưới đây là baseline đề xuất; chỉ tiêu định lượng sẽ được
xác định sau khi có dữ liệu thực tế.

## 11.1. Usability

-   Giao diện ưu tiên người dùng không chuyên kỹ thuật.
-   Sử dụng thuật ngữ nghiệp vụ dễ hiểu.
-   Thông báo lỗi chỉ rõ nguyên nhân và cách khắc phục khi có thể.
-   Mapping/cấu hình có xem trước.
-   Cảnh báo giải thích vì sao phát sinh.

## 11.2. Reliability

-   Không thay đổi file gốc.
-   Không hiển thị kết quả hoàn tất nếu xử lý chưa hoàn tất.
-   Có thể nhận diện phiên xử lý lỗi.
-   Lịch sử đã hoàn tất không bị ghi đè.
-   Có thể tái hiện kết quả dựa trên dữ liệu và phiên bản cấu hình đã
    lưu.

## 11.3. Performance

Thời gian xử lý phụ thuộc số hóa đơn, số dòng chi tiết, số rule và môi
trường triển khai. Cần benchmark bằng file thực tế; chưa đặt giới hạn
dòng hoặc thời gian cố định.

## 11.4. Security và Privacy

-   Chỉ thu thập/lưu dữ liệu cần thiết.
-   Có phân quyền theo permission; vai trò chỉ là mẫu gán sẵn (CR-020).
-   Có lịch sử hành động quan trọng.
-   Không đưa thông tin cá nhân không cần thiết vào log.
-   File xuất tránh rủi ro công thức Excel từ dữ liệu văn bản đầu vào.
-   Chính sách lưu trữ, mã hóa, sao lưu và xóa dữ liệu được chốt trong
    `plan.md`.

## 11.5. Maintainability và Extensibility

-   Rule và cấu hình có định danh, phiên bản và mô tả.
-   Có thể bổ sung nguồn dữ liệu và quy tắc mà không làm sai kết quả
    lịch sử.
-   Hai nền tảng có hợp đồng cấu hình chung.
-   Extension không mặc nhiên có quyền truy cập toàn bộ dữ liệu/tài
    nguyên.
-   Sandbox, permission và giới hạn tài nguyên của Extension Runtime
    được đặc tả trong plan.

## 11.6. Auditability

-   Lưu lịch sử nhập file, chạy rà soát, thay đổi cấu hình và xác minh
    cảnh báo.
-   Mỗi kết quả xác định được phiên bản rule/configuration.
-   Không sửa ngầm kết quả đã hoàn tất.
-   Điều chỉnh kết quả phải có dấu vết và lý do.

# 12. Quy tắc dữ liệu và giới hạn kết luận

## 12.1. Nguyên tắc dữ liệu

-   Dữ liệu thiếu khác dữ liệu bằng 0.
-   Dữ liệu không hợp lệ khác dữ liệu không áp dụng.
-   Không tự gộp bản ghi khi chưa có khóa và quy tắc hợp nhất.
-   Không tự loại hóa đơn hủy/trả hàng/hoàn tiền khi chưa có định nghĩa.
-   Không so sánh hai chỉ tiêu chỉ vì tên cột giống nhau.
-   Không coi chênh lệch tổng hợp là bằng chứng xác định một hóa đơn cụ
    thể.

## 12.2. Giới hạn kết luận

  -----------------------------------------------------------------------
  Tình huống                          Hệ thống có thể kết luận
  ----------------------------------- -----------------------------------
  Báo cáo và chi tiết có định nghĩa   Có/không có chênh lệch theo chỉ
  tương đương, dữ liệu đầy đủ         tiêu

  Báo cáo chỉ có số tổng hợp          Phát hiện chênh lệch tổng hợp,
                                      không tự xác định hóa đơn gây ra

  Không có sao kê ngân hàng           Không xác minh được tiền chuyển
                                      khoản thực nhận

  Không có sổ quỹ/biên bản kết ca     Không xác minh được tiền mặt thực
                                      thu

  Không có bill giấy                  Không phát hiện bill giấy in sai
                                      khi dữ liệu KiotViet đúng

  Không có chính sách khuyến mại      Chỉ kiểm tra tính toán nội bộ nếu
                                      đủ trường; không kết luận vi phạm
                                      chính sách

  Không có định nghĩa trả nhanh/trả   Không kết luận loại đơn; đưa vào
  chậm                                nhóm chưa xác định
  -----------------------------------------------------------------------

# 13. Kịch bản sử dụng

## UC-01 --- Nhập dữ liệu và tạo phiên

**Actor:** Kế toán/người rà soát.

**Tiền điều kiện:** Có quyền tạo phiên; có file báo cáo cuối ngày và
file chi tiết hóa đơn.

**Luồng chính:** 1. Tạo phiên. 2. Chọn kỳ. 3. Nhập hai file. 4. Hệ thống
kiểm tra cấu trúc và dữ liệu. 5. Người dùng xử lý mapping nếu cần. 6. Hệ
thống hiển thị trạng thái sẵn sàng.

**Ngoại lệ:** File lỗi, thiếu cột, không xác định được kỳ hoặc hai file
không cùng kỳ.

**Kết quả:** Phiên sẵn sàng hoặc bị chặn kèm lý do.

## UC-02 --- Chạy đối chiếu cuối ngày

**Actor:** Kế toán/người rà soát.

**Tiền điều kiện:** Phiên có dữ liệu hợp lệ và cấu hình được duyệt.

**Luồng chính:** 1. Người dùng chạy rà soát. 2. Hệ thống tính chỉ tiêu
từ chi tiết hóa đơn. 3. Đối chiếu với báo cáo tổng hợp. 4. Ghi nhận
pass/warning/insufficient data. 5. Người dùng xem chênh lệch.

**Kết quả:** Bảng đối chiếu và danh sách vấn đề.

## UC-03 --- Xác minh cảnh báo

**Actor:** Kế toán/người rà soát.

**Luồng chính:** 1. Mở cảnh báo. 2. Xem dữ liệu liên quan và lý do. 3.
Kiểm tra trên KiotViet/chứng từ. 4. Ghi nhận kết quả và ghi chú. 5. Cập
nhật trạng thái.

**Kết quả:** Cảnh báo có trạng thái xác minh và lịch sử.

## UC-04 --- Rà soát lại sau điều chỉnh

**Actor:** Kế toán/người rà soát.

**Luồng chính:** 1. Kế toán điều chỉnh trên KiotViet ngoài phần mềm. 2.
Xuất lại file. 3. Tạo phiên mới. 4. Chạy lại kiểm tra. 5. So sánh với
phiên cũ nếu chức năng so sánh được triển khai.

**Kết quả:** Phiên mới được tạo và lịch sử cũ được giữ nguyên.

## UC-05 --- Cấu hình mapping/rule

**Actor:** Người quản trị nghiệp vụ.

**Luồng chính:** 1. Mở khu vực cấu hình. 2. Chọn profile nguồn hoặc
rule. 3. Chỉnh sửa trường được phép. 4. Hệ thống validate. 5. Người dùng
xem trước. 6. Người có quyền kích hoạt phiên bản mới.

**Kết quả:** Cấu hình mới được lưu thành phiên bản riêng.

# 14. Điều kiện nghiệm thu MVP

MVP đáp ứng nghiệp vụ khi:

1.  Nhập được hai loại file Excel thực tế từ KiotViet đã xác nhận.
2.  Hiển thị và xử lý lỗi cấu trúc, thiếu cột và dữ liệu không hợp lệ.
3.  Mapping và chuẩn hóa theo cấu hình.
4.  Tính và đối chiếu chỉ tiêu đã được kế toán xác nhận.
5.  Không cộng trùng hóa đơn/dòng dữ liệu.
6.  Xử lý hóa đơn hủy, trả hàng, hoàn tiền và sai kỳ theo chính sách đã
    xác nhận.
7.  Thực hiện rule giảm giá, thanh toán/công nợ và phân loại đơn đã được
    duyệt.
8.  Phân biệt sai lệch, thiếu dữ liệu, không áp dụng và lỗi xử lý.
9.  Người dùng xem, lọc, xác minh và ghi chú cảnh báo.
10. Xuất được Excel kết quả.
11. Có lịch sử phiên rà soát và phiên bản cấu hình.
12. Kết quả truy vết được về nguồn dữ liệu và rule.
13. Có bộ dữ liệu kiểm thử được kế toán gán nhãn kỳ vọng.
14. Kết quả kiểm thử quan trọng khớp với kết quả tính tay đã xác nhận.

Không nghiệm thu rule chỉ dựa trên việc code chạy thành công. Cần dữ
liệu mẫu và kết quả kỳ vọng được người có thẩm quyền nghiệp vụ xác nhận.

# 15. Câu hỏi mở cần xác nhận

  -------------------------------------------------------------------------
  ID                Câu hỏi           Tác động            Mức độ
  ----------------- ----------------- ------------------- -----------------
  Q-001             Tên chính xác báo Định nghĩa đối      Blocker
                    cáo cuối ngày và  chiếu               
                    ý nghĩa từng chỉ                      
                    tiêu?                                 

  Q-002             File chi tiết là  Tổng hợp và chống   Blocker
                    một dòng/hóa đơn  trùng               
                    hay một dòng/sản                      
                    phẩm?                                 

  Q-003             Có file mẫu thực  Mapping và kiểm     Blocker
                    tế của cả hai     chứng               
                    nguồn không?                          

  Q-004             Kỳ đối chiếu xác  Phạm vi dữ liệu     Blocker
                    định theo ngày,                       
                    ca, nhân viên hay                     
                    tiêu chí nào?                         

  Q-005             Xử lý hóa đơn     Số hóa đơn và doanh Blocker
                    hủy, sửa, thay    thu                 
                    thế thế nào?                          

  Q-006             Trả hàng/hoàn     Doanh thu và thanh  Blocker
                    tiền thể hiện ở   toán                
                    file nào và tính                      
                    vào kỳ nào?                           

  Q-007             Báo cáo và chi    BC02                Blocker
                    tiết dùng định                        
                    nghĩa doanh thu                       
                    nào?                                  

  Q-008             Giảm giá được ghi DG01--DG05          Blocker
                    theo đơn vị, dòng                     
                    hay toàn hóa đơn?                     

  Q-009             Sản phẩm SALE     DG02--DG04          High
                    nhận diện bằng                        
                    trường nào? Giá                       
                    SALE có thay giá                      
                    gốc không?                            

  Q-010             Có bảng/chính     DG04                High
                    sách khuyến mại                       
                    chuẩn không?                          

  Q-011             Các phương thức   BC07, TC01          Blocker
                    thanh toán và                         
                    cách thể hiện                         
                    trong file?                           

  Q-012             Thanh toán nhiều  TC01--TC06          High
                    lần, đặt cọc,                         
                    tiền thừa và hoàn                     
                    tiền thể hiện thế                     
                    nào?                                  

  Q-013             Trường nào xác    TC01--TC06          Blocker
                    định khách cần                        
                    trả, đã trả và                        
                    còn nợ?                               

  Q-014             Chính sách xác    TN01, TN02, CH01    Blocker
                    định đơn trả                          
                    nhanh/trả chậm là                     
                    gì?                                   

  Q-015             Đơn COD và đơn    Phân loại đơn       High
                    giao hàng được                        
                    phân loại thế                         
                    nào?                                  

  Q-016             Hạn công nợ và    TC07, TC08          High
                    cách tính quá hạn                     
                    bao nhiêu ngày?                       

  Q-017             Có cần phân quyền Workflow/audit      Medium
                    người nhập, xác                       
                    minh và duyệt                         
                    không?                                

  Q-018             Ứng dụng chạy     Vận hành            Medium
                    Windows, macOS                        
                    hay cả hai?                           

  Q-019             Một người hay     Lưu trữ/quyền       Medium
                    nhiều người dùng                      
                    cùng làm việc                         
                    trên dữ liệu?                         

  Q-020             Thời hạn lưu dữ   Privacy/retention   Medium
                    liệu và yêu cầu                       
                    ẩn/xóa thông tin                      
                    cá nhân?                              
  -------------------------------------------------------------------------

Q-017 đã trả lời (12/12/2026, CR-020): có, phân quyền theo permission;
vai trò chỉ là mẫu gán sẵn. Q-019 được CR-020 trả lời một phần: nhiều tài
khoản trên một máy dùng chung dữ liệu (Q-20.16).

## 15.1. Dữ liệu cần cung cấp

-   File báo cáo cuối ngày đã ẩn thông tin cá nhân không cần thiết.
-   File chi tiết hóa đơn tương ứng cùng kỳ.
-   Giữ nguyên tên cột, sheet, kiểu dữ liệu và cấu trúc dòng.
-   Một số trường hợp mẫu đã biết là đúng.
-   Một số trường hợp mẫu đã biết có sai lệch.
-   Ví dụ hóa đơn hủy, trả hàng, hoàn tiền, thanh toán nhiều lần, giảm
    giá và công nợ nếu có.
-   Bảng/chính sách khuyến mại nếu cần kiểm tra mức giảm theo chính
    sách.

# 16. Quản lý thay đổi đặc tả

Mọi thay đổi ảnh hưởng đến hành vi nghiệp vụ, công thức, rule, dữ liệu
đầu vào hoặc tiêu chí nghiệm thu phải được ghi nhận.

Quy trình:

1.  Tạo Change Request.
2.  Mô tả lý do và nội dung thay đổi.
3.  Phân tích ảnh hưởng đến yêu cầu, rule, dữ liệu và acceptance
    criteria.
4.  Cập nhật spec.
5.  Review và phê duyệt.
6.  Cập nhật plan/tasks nếu có ảnh hưởng.
7.  Triển khai và kiểm thử theo phiên bản mới.

Không sửa yêu cầu đã duyệt một cách âm thầm trong quá trình implement.

# 17. Traceability Matrix

  -----------------------------------------------------------------------
  Requirement Group       Spec IDs                Test Coverage cần có
  ----------------------- ----------------------- -----------------------
  Session                 FR-SESSION-001          Tạo phiên, thiếu dữ
                                                  liệu, định danh

  Import                  FR-IMPORT-001..003      File hợp lệ, lỗi, thiếu
                                                  cột, dữ liệu thiếu

  Mapping                 FR-MAP-001              Mapping đúng/sai, lưu
                                                  và tái sử dụng

  Normalization           FR-NORM-001             Ngày, số tiền, mã,
                                                  trạng thái

  Reconciliation          BC01--BC09              Khớp, lệch, thiếu dữ
                                                  liệu, sai kỳ, trùng

  Discount                DG01--DG05              Giảm giá dòng, hóa đơn,
                                                  SALE, công thức

  Payment                 TC01--TC08              Đa phương thức, công
                                                  nợ, quá hạn, hoàn tiền

  Order Type              TN01--TN02, CH01        Trả nhanh, trả chậm,
                                                  chưa xác định

  Review                  FR-REVIEW-001..004      Trạng thái, ghi chú,
                                                  lịch sử, rà soát lại

  Export                  FR-EXPORT-001           Nội dung, tính nhất
                                                  quán, an toàn dữ liệu

  Configuration           Section 10              Validation, versioning,
                                                  rollback

  Auditability            Section 9, 11.6         Truy vết nguồn và phiên
                                                  bản
  -----------------------------------------------------------------------

# 18. Phê duyệt

  Vai trò                   Người xác nhận   Trạng thái   Ngày
  ------------------------- ---------------- ------------ ------
  Chủ dự án/Product Owner                    Pending      
  Đại diện kế toán                           Pending      
  Đại diện kỹ thuật                          Pending      

**Trạng thái hiện tại:** Draft --- chưa phải baseline được phê duyệt để
triển khai.

**Điều kiện chuyển sang Phase Plan:**

-   Chủ dự án xác nhận yêu cầu MVP và giới hạn phạm vi.
-   Hai file nguồn mẫu được cung cấp và cấu trúc được phân tích.
-   Kế toán xác nhận định nghĩa các chỉ tiêu đối chiếu quan trọng.
-   Quy tắc ảnh hưởng kết quả tài chính được xác nhận hoặc đánh dấu rõ
    là chưa triển khai.
-   Các câu hỏi blocker được giải quyết hoặc có quyết định chính thức về
    cách xử lý.

------------------------------------------------------------------------

**Kết thúc tài liệu --- SPECIFICATION v0.1.0**
