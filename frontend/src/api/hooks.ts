import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, accessToken } from "./client";
import type { AuthResponse, Cart, Category, Order, Product, ProductPage, ShippingAddress } from "./types";

export function useCategories() {
  return useQuery({
    queryKey: ["categories"],
    queryFn: () => api<Category[]>("/api/categories"),
  });
}

export function useProducts(q: string, category: string) {
  return useQuery({
    queryKey: ["products", q, category],
    queryFn: () => {
      const params = new URLSearchParams({ limit: "12" });
      if (q) params.set("q", q);
      if (category) params.set("category", category);
      return api<ProductPage>(`/api/products?${params}`);
    },
  });
}

export function useProduct(id: string) {
  return useQuery({
    queryKey: ["product", id],
    queryFn: () => api<Product>(`/api/products/${id}`),
  });
}

export function useCart() {
  const token = accessToken();
  return useQuery({
    queryKey: ["cart", token ?? "guest"],
    queryFn: () => api<Cart>("/api/cart"),
  });
}

export function useOrders(enabled: boolean) {
  return useQuery({
    queryKey: ["orders"],
    enabled,
    queryFn: () => api<Order[]>("/api/orders"),
    refetchInterval: (query) =>
      query.state.data?.some((order) => order.status === "PENDING") ? 3000 : false,
  });
}

export function useAddToCart() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (body: { product_id: string; name: string; qty: number; unit_price_cents: number }) =>
      api<Cart>("/api/cart", { method: "POST", body: JSON.stringify(body) }),
    onSuccess: (cart) => client.setQueryData(["cart", accessToken() ?? "guest"], cart),
  });
}

export function useUpdateCart() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (body: { product_id: string; qty: number }) =>
      api<Cart>("/api/cart", { method: "PATCH", body: JSON.stringify(body) }),
    onSuccess: (cart) => client.setQueryData(["cart", accessToken() ?? "guest"], cart),
  });
}

export function useRemoveCart() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (productId: string) => api<Cart>(`/api/cart/items/${productId}`, { method: "DELETE" }),
    onSuccess: (cart) => client.setQueryData(["cart", accessToken() ?? "guest"], cart),
  });
}

export function useLogin() {
  return useMutation({
    mutationFn: (body: { email: string; password: string }) =>
      api<AuthResponse>("/api/auth/login", { method: "POST", body: JSON.stringify(body) }),
  });
}

export function useRegister() {
  return useMutation({
    mutationFn: (body: { email: string; password: string }) =>
      api<AuthResponse>("/api/auth/register", { method: "POST", body: JSON.stringify(body) }),
  });
}

export function useCheckout() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (input: { shipping: ShippingAddress; card: { number: string; exp: string; cvc: string }; idempotencyKey: string }) =>
      api<Order>("/api/orders", {
        method: "POST",
        headers: { "Idempotency-Key": input.idempotencyKey },
        body: JSON.stringify({ shipping: input.shipping, card: input.card }),
      }),
    onSuccess: () => {
      client.invalidateQueries({ queryKey: ["cart"] });
      client.invalidateQueries({ queryKey: ["orders"] });
      client.invalidateQueries({ queryKey: ["products"] });
    },
  });
}

export function useShip() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => api<Order>(`/api/orders/${id}/ship`, { method: "POST" }),
    onSuccess: () => client.invalidateQueries({ queryKey: ["orders"] }),
  });
}
