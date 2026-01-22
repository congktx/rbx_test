Repo này tập trung giải quyết vấn đề xử lý file log để tìm ra những khách hàng phù hợp với yêu cầu.

File log mô tả thời gian khách hàng truy cập vào trang web, mỗi dòng có định dạng là

Timestamp PageID CustomerID

với Timestamp kiểu Integer, PageID kiểu String và CusomterID kiểu String.

Các file log mẫu nằm trong folder logs.

Sửa các biến trong file config.rs để thay đổi điều kiện tìm ra các khách hàng phù hợp.

Chạy câu lệnh trong terminal để chương trình thực thi:

```bash
cargo build
cargo run
```

Kết quả các khách hàng phù hợp sẽ nằm trong file loyal_customers.log
