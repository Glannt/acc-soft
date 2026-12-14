import { useRef, useState, type FormEvent } from "react";

import { loginErrorText } from "../lib/license";
import { useLicense } from "../lib/useLicense";
import { Button } from "./ui/button";
import { Input } from "./ui/input";

/** LIC-006: with no valid ticket nothing else opens; this is the only screen. */
export function LoginScreen() {
  const { login } = useLicense();
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const password = useRef<HTMLInputElement>(null);

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const accountId = String(new FormData(event.currentTarget).get("accountId") ?? "").trim();
    // The password is read once, handed over and wiped; it is never kept in state.
    const secret = password.current?.value ?? "";
    if (password.current) {
      password.current.value = "";
    }
    setBusy(true);
    setError(null);
    try {
      await login(accountId, secret);
    } catch (cause) {
      setError(loginErrorText(cause));
      password.current?.focus();
    } finally {
      setBusy(false);
    }
  };

  return (
    <main className="grid min-h-screen place-items-center">
      <form
        onSubmit={(event) => void submit(event)}
        aria-labelledby="login-title"
        aria-describedby={error ? "login-error" : undefined}
        className="grid w-[360px] gap-3 rounded-xl border border-line bg-surface p-6 shadow-paper"
      >
        <div>
          <p className="eyebrow">KiotViet · đối soát nội bộ</p>
          <h2 id="login-title" className="mt-0.5 mb-0">
            Đăng nhập
          </h2>
        </div>
        <label className="audit-field">
          <span className="aside-label">Mã tài khoản</span>
          <Input name="accountId" type="text" autoComplete="username" required autoFocus />
        </label>
        <label className="audit-field">
          <span className="aside-label">Mật khẩu</span>
          <Input ref={password} name="password" type="password" autoComplete="current-password" required />
        </label>
        {error && (
          <div id="login-error" className="notice notice-error" role="alert">
            <span className="notice-body">{error}</span>
          </div>
        )}
        <Button variant="primary" type="submit" disabled={busy}>
          {busy ? "Đang đăng nhập…" : "Đăng nhập"}
        </Button>
      </form>
    </main>
  );
}
