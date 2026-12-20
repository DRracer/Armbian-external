# nginx with PHP, static sites, and the SWAG container

## Static site

```
server {
    listen 80;
    server_name www.example.org;
    root /var/www/site;
    index index.html;
    location / {
        try_files $uri $uri/ =404;
    }
}
```

Files belong to a normal user; nginx (user `www-data`) only reads them:
`sudo mkdir -p /var/www/site && sudo chown -R <user>: /var/www/site`.

## PHP with php-fpm

```
sudo apt install nginx php-fpm
ls /run/php/                      # socket name has the PHP version, for example php8.4-fpm.sock
```

| Release | PHP | Socket |
|---|---|---|
| Debian trixie | 8.4 | `/run/php/php8.4-fpm.sock` |
| Ubuntu noble | 8.3 | `/run/php/php8.3-fpm.sock` |
| Ubuntu resolute | 8.5 | `/run/php/php8.5-fpm.sock` |

Site:

```
server {
    listen 80;
    server_name php.example.org;
    root /var/www/php;
    index index.php index.html;
    location / {
        try_files $uri $uri/ /index.php?$args;
    }
    location ~ \.php$ {
        include snippets/fastcgi-php.conf;
        fastcgi_pass unix:/run/php/php8.4-fpm.sock;
    }
}
```

Use the socket that `ls /run/php/` shows. Then `sudo nginx -t && sudo systemctl reload nginx`.
PHP settings: `/etc/php/<version>/fpm/php.ini`, then `sudo systemctl restart php<version>-fpm`.
Extensions: `apt search php-` (for example `php-mysql`, `php-gd`, `php-curl`, `php-xml`, `php-mbstring`).

## Useful nginx settings

- Upload size (default 1 MB): `client_max_body_size 512M;` in the `server` block.
- Long requests: `proxy_read_timeout 300;` in the `location` block.
- Only LAN clients: `allow 192.168.1.0/24; deny all;` in the `location` block.
- Basic login: `sudo apt install apache2-utils`, `sudo htpasswd -c /etc/nginx/.htpasswd <user>`, then
  `auth_basic "Restricted"; auth_basic_user_file /etc/nginx/.htpasswd;`.
- Redirect HTTP to HTTPS: certbot `--nginx` adds it.

## SWAG container (armbian-config)

SWAG is nginx, certbot and fail2ban in one LinuxServer container.

```
sudo armbian-config --api module_swag install      # the user runs it: it asks for the domain
sudo armbian-config --api module_swag status
sudo armbian-config --api module_swag password     # web login user and password (dialog boxes)
```

What `install` does:

- Asks for the domain in a dialog box, and sets the hostname of the machine to it.
- Publishes ports 80 and 443. No other web server can use them.
- Gets a Let's Encrypt certificate with HTTP validation. Port 80 must be reachable from the internet.
- Data: `/armbian/swag/config`. nginx files: `/armbian/swag/config/nginx/`.
- Joins the Docker network `lsio`. It reaches the other armbian-config containers by container name.

Proxy configurations: `/armbian/swag/config/nginx/proxy-confs/` has samples for many apps
(`<app>.subdomain.conf.sample`). Copy one without `.sample`, check the container name and port in it, then:

```
sudo docker restart swag
sudo docker logs --tail 50 swag
```

`module_swag remove` keeps `/armbian/swag`. `module_swag purge` deletes it, with the certificates. Ask first.

## Sources

- nginx: https://nginx.org/en/docs/, Debian wiki: https://wiki.debian.org/Nginx
- PHP: https://wiki.debian.org/PHP
- SWAG: https://docs.linuxserver.io/general/swag/, Armbian: `software/swag.md`
