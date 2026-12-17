import { ShoppingBag, UserRound } from "lucide-react";
import { Link } from "react-router-dom";
import { useCart } from "../api/hooks";
import { useShop } from "../state/shop";

export function Header() {
  const shop = useShop();
  const cart = useCart();
  const count = cart.data?.items.reduce((sum, item) => sum + item.qty, 0) ?? 0;

  return (
    <header className="sticky top-0 z-20 border-b border-stone-200/80 bg-[#f6f3ee]/90 backdrop-blur">
      <div className="mx-auto flex max-w-6xl items-center gap-4 px-4 py-3">
        <Link to="/" className="font-serif text-xl tracking-tight">
          Northwind Supply
        </Link>
        <nav className="ml-auto flex items-center gap-2 text-sm">
          <Link to="/orders" className="rounded-full px-3 py-1.5 hover:bg-white">
            Orders
          </Link>
          {shop.signedIn ? (
            <button className="rounded-full px-3 py-1.5 hover:bg-white" onClick={shop.signOut}>
              Sign out
            </button>
          ) : (
            <button className="inline-flex items-center gap-1 rounded-full px-3 py-1.5 hover:bg-white" onClick={shop.openAuth}>
              <UserRound size={16} />
              Sign in
            </button>
          )}
          <button
            className="inline-flex items-center gap-1 rounded-full bg-stone-900 px-3 py-1.5 text-white"
            onClick={shop.openCart}
          >
            <ShoppingBag size={16} />
            Cart
            <span className="min-w-5 rounded-full bg-white/15 px-1 text-center text-xs">{count}</span>
          </button>
        </nav>
      </div>
    </header>
  );
}
