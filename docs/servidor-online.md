# El servidor del modo ONLINE

El modo **ONLINE** necesita un servidor en Internet, siempre encendido, que se
monta una sola vez. Los jugadores no ven ni escriben ninguna dirección, y nadie
abre puertos en su casa.

El modo **TCP/IP** no usa nada de esto: sigue funcionando con `retzar-server` o
con SERVIDOR EN ESTE PC, como explica [multijugador.md](multijugador.md).

## Las dos piezas

| | `retzar-lobby` | `retzar-relay` |
|---|---|---|
| Qué hace | Lista de partidas, salas, códigos de invitación, quién entra, clasificatoria | Lleva las órdenes de cada partida empezada |
| Puerto | 47610 TCP | 47611 TCP |
| Si se para | No se ven ni se crean partidas; las empezadas siguen | Se cortan las partidas que llevaba |

El relay se conecta al lobby por un tercer puerto, el **47612**, que es privado:
no va cifrado y **nunca** debe abrirse a Internet. Con Docker ya queda en una
red interna.

El juego no se simula en el servidor. Cada ordenador calcula la partida entera,
y el servidor solo reparte las órdenes, así que basta con una máquina pequeña.

## Montarlo con Docker

Necesitas un VPS con Linux e IP pública, y en él Docker con Compose. Para
compilar la primera vez hacen falta unos 2 GB de memoria; para funcionar, mucho
menos.

1. Abre los puertos **TCP 47610 y 47611** en el cortafuegos del VPS, y también
   en el panel del proveedor si tiene uno propio. Con `ufw`:

   ```sh
   sudo ufw allow 47610/tcp
   sudo ufw allow 47611/tcp
   ```

2. Copia el código de ReTzar al servidor y entra en `deploy`:

   ```sh
   cd ReTzar/deploy
   ```

3. Prepara el servidor con su dominio o con su IP pública. No hace falta tener
   dominio:

   ```sh
   ./preparar.sh 203.0.113.7
   ```

   Crea el secreto que comparten lobby y relay, el certificado, el archivo
   `.env`, la carpeta `para-los-jugadores` y la carpeta `datos`, donde se
   guarda la clasificatoria.

4. Arranca:

   ```sh
   docker compose up -d --build
   docker compose ps
   ```

   Al cabo de medio minuto los dos deben salir como `healthy`.

5. Pon los dos archivos de `para-los-jugadores` (`online.json` y
   `online-ca.pem`) junto a `ReTzar.exe` en el ordenador de cada jugador. Lo
   más cómodo es meterlos en el zip que repartes. Con eso el botón **ONLINE** ya
   funciona.

Si usas un dominio, apúntalo solo a la dirección IPv4 (registro A). Por IPv6,
Docker puede mostrar a todos los jugadores como uno solo, y el límite de
conexiones por dirección los dejaría fuera.

## Mantenerlo

| Para | Orden, dentro de `deploy` |
|---|---|
| Ver qué pasa | `docker compose logs -f` |
| Parar | `docker compose down` |
| Poner otra versión | actualiza el código y `docker compose up -d --build` |
| Cambiar de IP o dominio | `./preparar.sh NUEVA` y `docker compose up -d` |

Al cambiar de versión se cortan las partidas en curso: hazlo cuando no haya
ninguna. Si cambias de IP o dominio, los jugadores necesitan el `online.json`
nuevo.

Si montaste el servidor antes de que existiera la clasificatoria, ejecuta otra
vez `./preparar.sh` con la misma dirección antes de arrancar la versión nueva:
crea la carpeta `datos` con el dueño que hace falta.

## La clasificatoria

Los puntos y las estadísticas del botón **RANKING** se calculan a partir de
`deploy/datos/clasificatoria.jsonl`, que tiene una línea por partida. **Haz una
copia de ese archivo de vez en cuando**: si se pierde, la clasificatoria empieza
de cero. Para recuperarla o llevarla a otro servidor, para el lobby, pon ahí el
archivo y arráncalo. Para empezar una temporada nueva, para el lobby y cámbiale
el nombre.

Hay dos listas, **1 vs 1** y **En equipo**, con puntos ELO: se empieza con 1200
y en cada partida se ganan o pierden hasta 32, más cuanto más fuerte es el
rival. En equipo cuenta la media de cada bando, y todos los de un bando ganan o
pierden lo mismo.

Una partida cuenta si:

- es ONLINE, en mapa aleatorio, sin ordenadores y sin trucos;
- juegan dos rivales, o dos equipos con el mismo número de personas;
- dura dos minutos o más y hay un ganador.

La sala dice antes de empezar si la partida contará y, si no, por qué. Quien se
va antes de que se decida la partida la pierde. Quien pierde la conexión tiene
un minuto para volver. Si se cortan todos a la vez, la partida no cuenta.

A cada jugador se le reconoce por una clave que el juego crea solo la primera
vez, sin registro ni contraseña. Está en el archivo `clave-jugador.txt`:

| Sistema | Carpeta |
|---|---|
| Linux | `~/.local/share/retzar/` |
| Windows | `%APPDATA%\ReTzar\` |
| macOS | `~/Library/Application Support/ReTzar/` |

Quien cambie de ordenador tiene que copiar ese archivo para conservar sus
puntos, y no debe dárselo a nadie. Si dos jugadores usan el mismo nombre, el
segundo sale con una marca detrás.

## Qué hay que guardar en secreto

- `deploy/secretos/`: el secreto de lobby y relay, y la clave del certificado.
- `deploy/autoridad/`: con su clave se pueden hacer certificados que el juego
  aceptaría. Guarda una copia fuera del servidor. Si la pierdes, habrá que
  repartir otro `online-ca.pem`.

Git no sube ninguna de las dos carpetas, ni `.env`. Los archivos de
`para-los-jugadores` no son secretos.

Si crees que el secreto se ha filtrado, borra `secretos/relay.txt`, ejecuta otra
vez `./preparar.sh` con la misma dirección y después
`docker compose up -d --force-recreate`.

## Con un certificado de Let's Encrypt

El certificado propio de `preparar.sh` cifra igual y dura diez años. Si aun así
prefieres uno de Let's Encrypt para tu dominio:

1. Copia `fullchain.pem` a `secretos/cert.pem` y `privkey.pem` a
   `secretos/clave.pem`, con el mismo dueño que tenían esos archivos.
2. Deja `online.json` sin la autoridad: `{"lobby": "juego.example.com"}`.
3. Repite la copia en cada renovación. No hay que reiniciar nada: los
   servidores leen el certificado nuevo ellos solos.

## Sin Docker

Con [Rust](https://rustup.rs) instalado, en Debian o Ubuntu:

```sh
sudo apt install build-essential pkg-config libasound2-dev
cargo build --release --locked --no-default-features \
    --bin retzar-lobby --bin retzar-relay
```

Los dos programas se configuran con variables de entorno:

| Variable | Para qué | Por defecto |
|---|---|---|
| `RETZAR_SECRET_FILE` o `RETZAR_SECRET` | secreto común, de 32 caracteres o más | obligatorio |
| `RETZAR_TLS_CERT`, `RETZAR_TLS_KEY` | certificado y clave (PEM) | obligatorio |
| `RETZAR_LOBBY_BIND` | lobby: jugadores | `0.0.0.0:47610` |
| `RETZAR_DATA` | lobby: carpeta donde guarda la clasificatoria | sin ella se pierde al parar |
| `RETZAR_LINK_BIND` | lobby: relays (privado) | `127.0.0.1:47612` |
| `RETZAR_RELAY_BIND` | relay: jugadores | `0.0.0.0:47611` |
| `RETZAR_LOBBY_LINK` | relay: puerto privado del lobby | `127.0.0.1:47612` |
| `RETZAR_RELAY_PUBLIC` | relay: `dirección:puerto` para los jugadores | obligatorio |
| `RETZAR_RELAY_GAMES` | relay: partidas a la vez | `200` |

`--help` las muestra y `--check` comprueba que el programa responde. Puede haber
varios relays, cada uno con su `RETZAR_RELAY_PUBLIC`. Si están en otra máquina,
únelos al lobby por una red privada (WireGuard, por ejemplo).

## Probarlo en tu ordenador

`compose.dev.yml` es la configuración de desarrollo. No cifra, y solo este
ordenador llega a sus puertos. No la uses en un servidor.

```sh
cd deploy
docker compose -f compose.dev.yml up --build
```

Junto al juego, un `online.json` con esto:

```json
{"lobby": "127.0.0.1", "tls": false}
```

Abre el juego dos veces desde dos carpetas distintas y juega contigo. Las dos
copias comparten la clave de jugador, así que esa partida no cuenta para la
clasificatoria. Para que cuente, arranca una de ellas con otra clave:
`RETZAR_KEY_FILE=/tmp/otro-jugador.txt ./retzar`. Aquí la clasificatoria se borra
al parar el lobby.

## Llevar la dirección dentro del juego

En vez de repartir `online.json`, se puede compilar el juego con la dirección
puesta: `RETZAR_LOBBY=juego.example.com cargo build …`. Sirve para un dominio
con certificado de Let's Encrypt. Si hay un `online.json`, manda ese archivo.

## Si algo falla

| El juego dice | Qué mirar |
|---|---|
| Esta copia del juego todavía no tiene un servidor… | Falta `online.json` junto al juego |
| ningún servidor responde en esa dirección y puerto | El lobby está parado, o la dirección no es esa |
| el servidor no responde (tiempo agotado) | El cortafuegos cierra el 47610 |
| No se puede acceder al servicio de partidas (relay) | El relay está parado, o el cortafuegos cierra el 47611 |
| el servidor no es el esperado (certificado no válido) | `online-ca.pem` es de otro servidor, o la dirección de `online.json` no es la que diste a `preparar.sh` |

## Lo que protege y lo que no

- Todo lo que envían los jugadores va cifrado. Cada uno recibe un pase firmado
  que vale 90 segundos, una sola vez y para una sola partida.
- Hay límites de conexiones, de mensajes y de datos por jugador. Las salas y
  partidas abandonadas se borran solas.
- No hay cuentas: cualquiera con el juego y `online.json` puede entrar en las
  partidas públicas y usar el nombre que quiera.
- La clasificatoria se fía de lo que cuentan los juegos de la partida, y si no
  coinciden, de la mayoría. Un juego modificado puede hacer que un 1 vs 1 no
  cuente, pero no ganarlo él solo. Alguien con dos ordenadores sí puede darse
  puntos jugando contra sí mismo.
- Una partida pasa por la memoria de un relay. Si ese relay se reinicia, la
  partida se pierde.
- Un ataque que sature la línea del VPS solo lo puede parar el proveedor.
