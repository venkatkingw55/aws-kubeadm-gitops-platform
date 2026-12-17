import { Minus, Plus, Trash2, X } from "lucide-react";
import { Link } from "react-router-dom";
import { money } from "../api/client";
import { useCart, useRemoveCart, useUpdateCart } from "../api/hooks";
import { useShop } from "../state/shop";

export function CartDrawer() {
  const shop = useShop();
  const cart = useCart();
  const update = useUpdateCart();
  const remove = useRemoveCart();
  if (!shop.cartOpen) return null;
  const items = cart.data?.items ?? [];

  return (
    <div className="fixed inset-0 z-30 flex justify-end bg-stone-900/40">
      <button className="h-full flex-1" aria-label="Close cart" onClick={shop.closeCart} />
      <aside className="flex h-full w-full max-w-md flex-col bg-[#f6f3ee] shadow-2xl">
        <div className="flex items-center justify-between border-b border-stone-200 px-4 py-3">
          <h2 className="font-serif text-2xl">Cart</h2>
          <button onClick={shop.closeCart} aria-label="Close">
            <X size={18} />
          </button>
        </div>
        <div className="flex-1 space-y-3 overflow-auto p-4">
          {cart.isLoading && <p className="text-sm text-stone-500">Loading cart…</p>}
          {items.length === 0 && !cart.isLoading && <p className="text-sm text-stone-500">Your cart is empty.</p>}
          {items.map((item) => (
            <div key={item.product_id} className="rounded-2xl bg-white p-3 ring-1 ring-stone-200">
              <div className="flex items-start justify-between gap-3">
                <div>
                  <p className="font-medium">{item.name}</p>
                  <p className="text-sm text-stone-500">{money(item.unit_price_cents)}</p>
                </div>
                <button aria-label="Remove" onClick={() => remove.mutate(item.product_id)}>
                  <Trash2 size={16} />
                </button>
              </div>
              <div className="mt-3 inline-flex items-center gap-2 rounded-full border border-stone-300 px-2 py-1">
                <button aria-label="Decrease" onClick={() => update.mutate({ product_id: item.product_id, qty: item.qty - 1 })}>
                  <Minus size={14} />
                </button>
                <span className="w-6 text-center text-sm">{item.qty}</span>
                <button aria-label="Increase" onClick={() => update.mutate({ product_id: item.product_id, qty: Math.min(20, item.qty + 1) })}>
                  <Plus size={14} />
                </button>
              </div>
            </div>
          ))}
        </div>
        <div className="border-t border-stone-200 p-4">
          <div className="mb-3 flex items-center justify-between">
            <span>Subtotal</span>
            <span className="font-medium">{money(cart.data?.subtotal_cents ?? 0)}</span>
          </div>
          <Link
            to="/checkout"
            onClick={shop.closeCart}
            className={`block rounded-xl py-2.5 text-center text-white ${items.length === 0 ? "pointer-events-none bg-stone-400" : "bg-amber-700"}`}
          >
            Checkout
          </Link>
        </div>
      </aside>
    </div>
  );
}
