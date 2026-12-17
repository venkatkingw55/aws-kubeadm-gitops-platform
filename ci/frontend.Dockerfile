FROM nginx:1.28-alpine

COPY ci/nginx.conf /etc/nginx/conf.d/default.conf
COPY frontend/dist /usr/share/nginx/html
