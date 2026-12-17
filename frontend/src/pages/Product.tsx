import { useState } from "react";
import { Link, useParams } from "react-router-dom";
import { money } from "../api/client";
import { useAddToCart, useProduct } from "../api/hooks";
import { StockBadge } from "../components/StockBadge";
import { useShop } from "../state/shop";

export function ProductPage() {
  const { id = "" } = useParams();
  const product = useProduct(id);
  const add = useAddToCart();
  const shop = useShop();
  const [qty, setQty] = useState(1);
  const item = product.data;
  const specs = item ? Object.entries(item.specs) : [];

  return (
    <div>
      <Link to="/" className="text-sm text-stone-500">
        Back to catalog
      </Link>
      {product.isLoading && <p className="mt-6">Loading…</p>}
      {product.isError && <p className="mt-6 text-rose-700">{product.error.message}</p>}
      {item && (
        <div className="mt-4 grid gap-8 md:grid-cols-[1.1fr_0.9fr]">
          <div className="rounded-3xl bg-stone-900 p-8 text-white">
            <p className="text-sm uppercase tracking-[0.18em] text-amber-200">{item.category_name}</p>
            <h1 className="mt-3 font-serif text-4xl">{item.name}</h1>
            <p className="mt-4 max-w-prose text-stone-300">{item.description}</p>
          </div>
          <div className="rounded-3xl bg-white p-6 ring-1 ring-stone-200">
            <div className="flex items-center justify-between">
              <span className="font-serif text-3xl">{money(item.price_cents)}</span>
              <StockBadge label={item.stock_label} />
            </div>
            <p className="mt-2 text-sm text-stone-500">
              {item.rating.toFixed(1)} / 5 · {item.stock} available
            </p>
            <dl className="mt-6 space-y-2 text-sm">
              {specs.map(([key, value]) => (
                <div key={key} className="flex justify-between gap-4 border-b border-stone-100 py-2">
                  <dt className="text-stone-500">{key}</dt>
                  <dd>{String(value)}</dd>
                </div>
              ))}
            </dl>
            <label className="mt-6 block text-sm">
              Quantity
              <input
                type="number"
                min={1}
                max={20}
                value={qty}
                onChange={(event) => setQty(Number(event.target.value))}
                className="mt-1 w-24 rounded-xl border border-stone-300 px-3 py-2"
              />
            </label>
            {add.isError && <p className="mt-3 text-sm text-rose-700">{add.error.message}</p>}
            <button
              disabled={item.stock === 0 || add.isPending}
              className="mt-4 w-full rounded-xl bg-amber-700 py-2.5 text-white disabled:opacity-50"
              onClick={async () => {
                await add.mutateAsync({
                  product_id: item.id,
                  name: item.name,
                  qty,
                  unit_price_cents: item.price_cents,
                });
                shop.openCart();
              }}
            >
              Add to cart
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
