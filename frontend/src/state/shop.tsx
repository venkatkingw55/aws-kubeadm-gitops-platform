import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import { accessToken, clearSession, currentEmail } from "../api/client";

type ShopContextValue = {
  email: string | null;
  signedIn: boolean;
  cartOpen: boolean;
  authOpen: boolean;
  openCart: () => void;
  closeCart: () => void;
  openAuth: () => void;
  closeAuth: () => void;
  signOut: () => void;
  refreshAuth: () => void;
};

const ShopContext = createContext<ShopContextValue | null>(null);

export function ShopProvider({ children }: { children: ReactNode }) {
  const [email, setEmail] = useState<string | null>(currentEmail());
  const [cartOpen, setCartOpen] = useState(false);
  const [authOpen, setAuthOpen] = useState(false);

  useEffect(() => {
    const sync = () => setEmail(currentEmail());
    window.addEventListener("shop-auth", sync);
    window.addEventListener("storage", sync);
    return () => {
      window.removeEventListener("shop-auth", sync);
      window.removeEventListener("storage", sync);
    };
  }, []);

  const value: ShopContextValue = {
    email,
    signedIn: Boolean(accessToken()),
    cartOpen,
    authOpen,
    openCart: () => setCartOpen(true),
    closeCart: () => setCartOpen(false),
    openAuth: () => setAuthOpen(true),
    closeAuth: () => setAuthOpen(false),
    signOut: () => {
      clearSession();
      setEmail(null);
    },
    refreshAuth: () => setEmail(currentEmail()),
  };

  return <ShopContext.Provider value={value}>{children}</ShopContext.Provider>;
}

export function useShop() {
  const value = useContext(ShopContext);
  if (!value) throw new Error("ShopProvider missing");
  return value;
}
