FROM nginx:1.28-alpine

RUN apk upgrade --no-cache

COPY ci/nginx.conf /etc/nginx/conf.d/default.conf
COPY frontend/dist /usr/share/nginx/html
