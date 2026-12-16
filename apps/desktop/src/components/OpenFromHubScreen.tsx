import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "./ui/card";

/**
 * CR-039 LIC-020: with no valid ticket nothing else opens. The app has no
 * sign-in of its own: the user signs in once in PortableSoftwareHub, which
 * hands the ticket over; this screen then gives way on its own.
 */
export function OpenFromHubScreen() {
  return (
    <main className="grid min-h-screen place-items-center">
      <Card className="w-[400px]" role="status" aria-labelledby="hub-title">
        <CardHeader>
          <CardDescription className="eyebrow">KiotViet · đối soát nội bộ</CardDescription>
          <CardTitle id="hub-title" role="heading" aria-level={2}>
            Mở Sổ Cái từ PortableSoftwareHub
          </CardTitle>
        </CardHeader>
        <CardContent className="grid gap-2 text-sm">
          <p className="m-0">
            Sổ Cái dùng tài khoản đăng nhập ở PortableSoftwareHub. Mở Hub, đăng nhập, rồi bấm <strong>Mở</strong> ở
            thẻ Sổ Cái.
          </p>
          <p className="m-0 text-muted-foreground">
            Nếu Hub đã đăng nhập, cửa sổ này tự vào trong giây lát. Đăng xuất ở Hub thì Sổ Cái cũng đăng xuất.
          </p>
        </CardContent>
      </Card>
    </main>
  );
}
