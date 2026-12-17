import { useState } from "react";
import { Link } from "react-router-dom";
import { money } from "../api/client";
import { useCart, useCheckout } from "../api/hooks";
import type { Order, ShippingAddress } from "../api/types";
import { useShop } from "../state/shop";

const empty: ShippingAddress = {
  full_name: "",
  line1: "",
  city: "",
  postal_code: "",
  country: "",
};

export function Checkout() {
  const shop = useShop();
  const cart = useCart();
  const checkout = useCheckout();
  const [shipping, setShipping] = useState<ShippingAddress>(empty);
  const [card, setCard] = useState({ number: "", exp: "", cvc: "" });
  const [order, setOrder] = useState<Order | null>(null);
  const [key] = useState(() => crypto.randomUUID());

  if (!shop.signedIn) {
    return (
      <div className="rounded-3xl bg-white p-6 ring-1 ring-stone-200">
        <h1 className="font-serif text-3xl">Checkout</h1>
        <p className="mt-2 text-stone-600">Sign in to place an order.</p>
        <button className="mt-4 rounded-xl bg-stone-900 px-4 py-2 text-white" onClick={shop.openAuth}>
          Sign in
        </button>
      </div>
    );
  }

  if (order) {
    return (
      <div className="rounded-3xl bg-white p-6 ring-1 ring-stone-200">
        <p className="text-sm uppercase tracking-[0.16em] text-amber-700">Order placed</p>
        <h1 className="mt-2 font-serif text-3xl">{order.status}</h1>
        <p className="mt-2 text-stone-600">
          {money(order.subtotal_cents)} charged to a card ending {order.card_last4}. Status updates on the orders page.
        </p>
        <ul className="mt-4 space-y-1 text-sm">
          {order.items.map((item) => (
            <li key={item.product_id}>
              {item.qty} × {item.name}
            </li>
          ))}
        </ul>
        <Link to="/orders" className="mt-6 inline-block rounded-xl bg-stone-900 px-4 py-2 text-white">
          Track orders
        </Link>
      </div>
    );
  }

  const items = cart.data?.items ?? [];

  function setField(field: keyof ShippingAddress, value: string) {
    setShipping((current) => ({ ...current, [field]: value }));
  }

  return (
    <form
      className="grid gap-6 lg:grid-cols-[1.2fr_0.8fr]"
      onSubmit={async (event) => {
        event.preventDefault();
        const placed = await checkout.mutateAsync({ shipping, card, idempotencyKey: key });
        setOrder(placed);
      }}
    >
      <div className="space-y-4 rounded-3xl bg-white p-6 ring-1 ring-stone-200">
        <h1 className="font-serif text-3xl">Shipping</h1>
        {(
          [
            ["full_name", "Full name"],
            ["line1", "Address"],
            ["city", "City"],
            ["postal_code", "Postal code"],
            ["country", "Country"],
          ] as const
        ).map(([field, label]) => (
          <label key={field} className="block text-sm">
            {label}
            <input
              required
              value={shipping[field]}
              onChange={(event) => setField(field, event.target.value)}
              className="mt-1 w-full rounded-xl border border-stone-300 px-3 py-2"
            />
          </label>
        ))}
        <h2 className="pt-2 font-serif text-2xl">Payment</h2>
        <p className="text-sm text-stone-500">Simulated card. A number ending in 0000 is declined.</p>
        <label className="block text-sm">
          Card number
          <input
            required
            inputMode="numeric"
            value={card.number}
            onChange={(event) => setCard({ ...card, number: event.target.value })}
            className="mt-1 w-full rounded-xl border border-stone-300 px-3 py-2"
          />
        </label>
        <div className="grid grid-cols-2 gap-3">
          <label className="block text-sm">
            Expiry
            <input
              required
              placeholder="12/28"
              value={card.exp}
              onChange={(event) => setCard({ ...card, exp: event.target.value })}
              className="mt-1 w-full rounded-xl border border-stone-300 px-3 py-2"
            />
          </label>
          <label className="block text-sm">
            CVC
            <input
              required
              value={card.cvc}
              onChange={(event) => setCard({ ...card, cvc: event.target.value })}
              className="mt-1 w-full rounded-xl border border-stone-300 px-3 py-2"
            />
          </label>
        </div>
        {checkout.isError && <p className="text-sm text-rose-700">{checkout.error.message}</p>}
      </div>
      <aside className="h-fit rounded-3xl bg-white p-6 ring-1 ring-stone-200">
        <h2 className="font-serif text-2xl">Summary</h2>
        <ul className="mt-4 space-y-2 text-sm">
          {items.map((item) => (
            <li key={item.product_id} className="flex justify-between gap-3">
              <span>
                {item.qty} × {item.name}
              </span>
              <span>{money(item.unit_price_cents * item.qty)}</span>
            </li>
          ))}
        </ul>
        <div className="mt-4 flex justify-between border-t border-stone-200 pt-3 font-medium">
          <span>Subtotal</span>
          <span>{money(cart.data?.subtotal_cents ?? 0)}</span>
        </div>
        <button
          disabled={items.length === 0 || checkout.isPending}
          className="mt-4 w-full rounded-xl bg-amber-700 py-2.5 text-white disabled:opacity-50"
        >
          {checkout.isPending ? "Placing order…" : "Place order"}
        </button>
      </aside>
    </form>
  );
}
