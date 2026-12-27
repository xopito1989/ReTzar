#!/bin/sh
# Prepares this folder for compose.yml: the secret between lobby and relay, a
# certificate, .env, and what the players need beside the game.
#
#   ./preparar.sh DOMINIO_O_IP
#
# Running it again keeps the secret, the authority and the ranking, and makes a new
# certificate; the players' files stay valid.
set -eu
cd "$(dirname "$0")"
host=${1:-}
case $host in
    ''|*[!A-Za-z0-9.-]*|-*)
        echo "Uso: ./preparar.sh DOMINIO_O_IP   (por ejemplo juego.example.com o 203.0.113.7)" >&2
        exit 1 ;;
esac
command -v openssl >/dev/null || { echo "Falta openssl: sudo apt install openssl" >&2; exit 1; }
umask 077
mkdir -p secretos autoridad datos para-los-jugadores

[ -s secretos/relay.txt ] || openssl rand -hex 32 > secretos/relay.txt

# An authority of our own, which the game trusts through its online.json: it
# serves for a bare IP too, and nothing has to be renewed every few months.
if [ ! -s autoridad/clave.pem ]; then
    openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes \
        -keyout autoridad/clave.pem -out autoridad/cert.pem -days 7300 \
        -subj "/CN=ReTzar online" \
        -addext "keyUsage=critical,keyCertSign,cRLSign"
fi
case $host in
    *[!0-9.]*) name=DNS:$host ;;
    *) name=IP:$host ;;
esac
printf 'subjectAltName=%s\nbasicConstraints=critical,CA:FALSE\nextendedKeyUsage=serverAuth\n' \
    "$name" > secretos/ext
openssl req -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes \
    -keyout secretos/clave.pem -out secretos/peticion -subj "/CN=ReTzar"
openssl x509 -req -in secretos/peticion -days 3650 -extfile secretos/ext \
    -CA autoridad/cert.pem -CAkey autoridad/clave.pem \
    -set_serial "0x$(openssl rand -hex 16)" -out secretos/cert.pem
rm secretos/ext secretos/peticion

# The containers run as whoever owns the secrets and the ranking, but never as root.
uid=$(id -u) gid=$(id -g)
if [ "$uid" = 0 ]; then
    uid=65534 gid=65534
    chown -R $uid:$gid secretos datos
fi
[ -f .env ] || cp .env.example .env
sed -e "s/^RETZAR_HOST=.*/RETZAR_HOST=$host/" \
    -e "s/^RETZAR_UID=.*/RETZAR_UID=$uid/" \
    -e "s/^RETZAR_GID=.*/RETZAR_GID=$gid/" .env > .env.new
mv .env.new .env

port=$(sed -n 's/^RETZAR_LOBBY_PORT=//p' .env)
cp autoridad/cert.pem para-los-jugadores/online-ca.pem
printf '{"lobby": "%s:%s", "authority": "online-ca.pem"}\n' "$host" "${port:-47610}" \
    > para-los-jugadores/online.json
chmod 755 para-los-jugadores
chmod 644 para-los-jugadores/*

echo
echo "Listo. Ahora: docker compose up -d --build"
echo "Los dos archivos de para-los-jugadores/ van junto a ReTzar en cada ordenador."
echo "Guarda una copia de autoridad/ en otro sitio y no se la des a nadie."
echo "En datos/ se guarda la clasificatoria: copiala de vez en cuando."
