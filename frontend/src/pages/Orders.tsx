import { money } from "../api/client";
import { useOrders, useShip } from "../api/hooks";
import { useShop } from "../state/shop";

const tones: Record<string, string> = {
  PENDING: "bg-amber-100 text-amber-900",
  CONFIRMED: "bg-emerald-100 text-emerald-800",
  FAILED: "bg-rose-100 text-rose-800",
  SHIPPED: "bg-sky-100 text-sky-900",
};

export function Orders() {
  const shop = useShop();
  const orders = useOrders(shop.signedIn);
  const ship = useShip();

  if (!shop.signedIn) {
    return (
      <div className="rounded-3xl bg-white p-6 ring-1 ring-stone-200">
        <h1 className="font-serif text-3xl">Orders</h1>
        <p className="mt-2 text-stone-600">Sign in to see purchases.</p>
        <button className="mt-4 rounded-xl bg-stone-900 px-4 py-2 text-white" onClick={shop.openAuth}>
          Sign in
        </button>
      </div>
    );
  }

  return (
    <div>
      <h1 className="font-serif text-4xl">Orders</h1>
      <p className="mt-1 text-sm text-stone-500">Pending orders refresh every few seconds.</p>
      {orders.isLoading && <p className="mt-6">Loading…</p>}
      {orders.isError && <p className="mt-6 text-rose-700">{orders.error.message}</p>}
      {orders.data?.length === 0 && <p className="mt-6 text-stone-500">No orders yet.</p>}
      <div className="mt-6 space-y-4">
        {orders.data?.map((order) => (
          <article key={order.id} className="rounded-3xl bg-white p-5 ring-1 ring-stone-200">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <p className="text-sm text-stone-500">{new Date(order.created_at).toLocaleString()}</p>
                <p className="font-medium">{money(order.subtotal_cents)} · card {order.card_last4}</p>
              </div>
              <span className={`rounded-full px-2 py-0.5 text-xs font-medium ${tones[order.status]}`}>{order.status}</span>
            </div>
            <ul className="mt-3 text-sm text-stone-600">
              {order.items.map((item) => (
                <li key={item.product_id}>
                  {item.qty} × {item.name}
                </li>
              ))}
            </ul>
            <p className="mt-2 text-sm text-stone-500">
              {order.shipping.full_name}, {order.shipping.line1}, {order.shipping.city}
            </p>
            {order.status === "CONFIRMED" && (
              <button
                className="mt-3 rounded-xl bg-stone-900 px-3 py-1.5 text-sm text-white"
                onClick={() => ship.mutate(order.id)}
              >
                Mark shipped
              </button>
            )}
          </article>
        ))}
      </div>
    </div>
  );
}
