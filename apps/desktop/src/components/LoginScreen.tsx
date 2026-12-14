import { zodResolver } from "@hookform/resolvers/zod";
import { useState } from "react";
import { useForm } from "react-hook-form";
import { z } from "zod";

import { loginErrorText } from "../lib/license";
import { useLicense } from "../lib/useLicense";
import { Alert, AlertDescription } from "./ui/alert";
import { Button } from "./ui/button";
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "./ui/card";
import { Field, FieldError, FieldGroup, FieldLabel } from "./ui/field";
import { Input } from "./ui/input";

/** Format checks only (CR-032); the account and password are checked by the server. */
const loginSchema = z.object({
  accountId: z.string().trim().min(1, "Nhập mã tài khoản."),
  password: z.string().min(1, "Nhập mật khẩu."),
});
type LoginValues = z.infer<typeof loginSchema>;

/** LIC-006: with no valid ticket nothing else opens; this is the only screen. */
export function LoginScreen() {
  const { login } = useLicense();
  const [error, setError] = useState<string | null>(null);
  const form = useForm<LoginValues>({
    resolver: zodResolver(loginSchema),
    defaultValues: { accountId: "", password: "" },
  });
  const { errors, isSubmitting } = form.formState;

  const submit = async ({ accountId, password }: LoginValues) => {
    // The password is read once, handed over and wiped from the form at once.
    form.resetField("password");
    setError(null);
    try {
      await login(accountId, password);
    } catch (cause) {
      setError(loginErrorText(cause));
      form.setFocus("password");
    }
  };

  return (
    <main className="grid min-h-screen place-items-center">
      <Card className="w-[360px]">
        <form
          onSubmit={(event) => void form.handleSubmit(submit)(event)}
          aria-labelledby="login-title"
          aria-describedby={error ? "login-error" : undefined}
          noValidate
          className="flex flex-col gap-6"
        >
          <CardHeader>
            <CardDescription className="eyebrow">KiotViet · đối soát nội bộ</CardDescription>
            <CardTitle id="login-title" role="heading" aria-level={2}>
              Đăng nhập
            </CardTitle>
          </CardHeader>
          <CardContent>
            <FieldGroup>
              <Field data-invalid={errors.accountId ? true : undefined}>
                <FieldLabel htmlFor="login-account">Mã tài khoản</FieldLabel>
                <Input
                  id="login-account"
                  type="text"
                  autoComplete="username"
                  autoFocus
                  aria-invalid={errors.accountId ? true : undefined}
                  {...form.register("accountId")}
                />
                <FieldError errors={[errors.accountId]} />
              </Field>
              <Field data-invalid={errors.password ? true : undefined}>
                <FieldLabel htmlFor="login-password">Mật khẩu</FieldLabel>
                <Input
                  id="login-password"
                  type="password"
                  autoComplete="current-password"
                  aria-invalid={errors.password ? true : undefined}
                  {...form.register("password")}
                />
                <FieldError errors={[errors.password]} />
              </Field>
              {error && (
                <Alert variant="destructive" id="login-error">
                  <AlertDescription>{error}</AlertDescription>
                </Alert>
              )}
            </FieldGroup>
          </CardContent>
          <CardFooter>
            <Button type="submit" className="w-full" disabled={isSubmitting}>
              {isSubmitting ? "Đang đăng nhập…" : "Đăng nhập"}
            </Button>
          </CardFooter>
        </form>
      </Card>
    </main>
  );
}
