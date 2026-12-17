import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { X } from "lucide-react";
import { saveSession } from "../api/client";
import { useLogin, useRegister } from "../api/hooks";
import { useShop } from "../state/shop";

export function AuthModal() {
  const shop = useShop();
  const client = useQueryClient();
  const login = useLogin();
  const register = useRegister();
  const [mode, setMode] = useState<"login" | "register">("login");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const pending = login.isPending || register.isPending;
  const error = login.error ?? register.error;

  if (!shop.authOpen) return null;

  async function submit(event: React.FormEvent) {
    event.preventDefault();
    const body = { email, password };
    const auth = mode === "login" ? await login.mutateAsync(body) : await register.mutateAsync(body);
    saveSession(auth);
    shop.refreshAuth();
    shop.closeAuth();
    await client.invalidateQueries({ queryKey: ["cart"] });
  }

  return (
    <div className="fixed inset-0 z-40 flex items-end justify-center bg-stone-900/40 p-4 sm:items-center">
      <form onSubmit={submit} className="w-full max-w-md rounded-2xl bg-white p-5 shadow-xl">
        <div className="mb-4 flex items-center justify-between">
          <h2 className="font-serif text-2xl">{mode === "login" ? "Sign in" : "Create account"}</h2>
          <button type="button" onClick={shop.closeAuth} aria-label="Close">
            <X size={18} />
          </button>
        </div>
        <label className="mb-3 block text-sm">
          Email
          <input
            className="mt-1 w-full rounded-xl border border-stone-300 px-3 py-2"
            type="email"
            required
            value={email}
            onChange={(event) => setEmail(event.target.value)}
          />
        </label>
        <label className="mb-3 block text-sm">
          Password
          <input
            className="mt-1 w-full rounded-xl border border-stone-300 px-3 py-2"
            type="password"
            required
            minLength={8}
            value={password}
            onChange={(event) => setPassword(event.target.value)}
          />
        </label>
        {error && <p className="mb-3 text-sm text-rose-700">{error.message}</p>}
        <button disabled={pending} className="w-full rounded-xl bg-amber-700 py-2.5 text-white disabled:opacity-60">
          {pending ? "Please wait" : mode === "login" ? "Sign in" : "Register"}
        </button>
        <button
          type="button"
          className="mt-3 w-full text-sm text-stone-600"
          onClick={() => {
            login.reset();
            register.reset();
            setMode(mode === "login" ? "register" : "login");
          }}
        >
          {mode === "login" ? "Need an account? Register" : "Already registered? Sign in"}
        </button>
      </form>
    </div>
  );
}
