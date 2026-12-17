FROM alpine:3.23

RUN apk upgrade --no-cache \
    && apk add --no-cache nginx \
    && rm -f /etc/nginx/http.d/default.conf \
    && mkdir -p /usr/share/nginx/html

COPY ci/nginx.conf /etc/nginx/http.d/default.conf
COPY frontend/dist /usr/share/nginx/html

EXPOSE 80
CMD ["nginx", "-g", "daemon off;"]
