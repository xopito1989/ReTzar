# Partidas en red de ReTzar

Las partidas en red funcionan con un servidor de salas: los jugadores se
conectan a él, ven las salas abiertas, entran en una y juegan. El servidor
reparte las órdenes de cada jugador en turnos de 0,1 segundos; cada juego
simula la partida entera por su cuenta y comprueba cada 2 segundos que
todos ven lo mismo.

## Jugar

1. Menú principal → **Multijugador**.
2. Escribe en **Servidor** la dirección del servidor (IP o nombre; el
   puerto por defecto es 47600, otro se escribe así: `mi.servidor.com:5000`).
3. **BUSCAR** muestra las salas. Elige una y pulsa **UNIRSE** (si tiene
   contraseña, escríbela antes en **Contraseña**).
4. O pulsa **CREAR** para abrir tu propia sala. Con contraseña la sala es
   privada: solo entra quien la sepa.
5. En la sala, el anfitrión elige **MAPA ALEATORIO** o **MISIÓN EXISTENTE**,
   ajusta la partida y pulsa **JUGAR**. Los puestos que sobran los juega
   el ordenador.
6. Durante la partida, Enter abre el chat.
7. La tecla **Pausa** para la partida para todos; cualquiera la reanuda con
   la misma tecla. Mientras tanto nadie puede hacer nada en la partida, salvo
   escribir en el chat.
8. Para darte por vencido, abre el menú de la partida y pulsa **RENDIRSE**.
   Pierdes el control de tus unidades. Si solo erais dos, gana el otro y los
   dos veis el mapa entero, sin niebla. Si sois más, los demás siguen jugando y
   tú puedes mirar y usar el chat hasta que pulses **DESCONECTAR** en ese mismo
   menú; ahí termina la partida para ti, con el mapa entero, la repetición y
   las estadísticas.

En todas las casillas de texto se puede pegar con **Ctrl+V**.

## Montar el servidor

Hay tres maneras, de la más cómoda a la más sencilla:

- **Un servidor propio siempre encendido** (un VPS barato o un PC de casa):
  ejecuta `retzar-server` (o `retzar-server.exe`). Abre el puerto TCP 47600
  en el cortafuegos y, si está en casa, redirígelo en el router a ese PC.
  Todos escriben la IP pública o el dominio de ese ordenador.
  Opciones: `--port PUERTO`, `--bind DIRECCIÓN`.
- **Desde el propio juego**: en la pantalla Multijugador pulsa
  **SERVIDOR EN ESTE PC**. Ese juego hace de servidor mientras está abierto;
  los demás escriben tu IP pública (con el puerto 47600 abierto en el router).
- **Hamachi o Radmin VPN**: igual que la anterior, pero los demás escriben
  tu IP de Hamachi/Radmin y no hace falta tocar el router.

Todos los jugadores deben tener la misma versión de ReTzar; el servidor
rechaza versiones distintas.

Si Windows no deja escribir en la carpeta de ReTzar (por ejemplo, dentro de
«Archivos de programa»), las opciones y las partidas se guardan en
`%APPDATA%\ReTzar`; en Linux, en `~/.local/share/ReTzar`.

## Mapas propios

Pon los mapas (`.wmp`) en una carpeta `Maps` junto a `ReTzar.exe` (al lado
de `ReTzar.dat`). Salen en **Misión existente**, después de los que trae
`ReTzar.dat`. Para jugarlos en red, todos los jugadores necesitan el mismo
archivo en su carpeta `Maps`; a quien le falte, el juego se lo dice.

## Límites conocidos

- Las partidas en red no se guardan ni se cargan.
- Si un jugador se desconecta, los demás siguen y su reino se queda quieto.
- Si aparece el aviso de partida desincronizada, avisad: es un fallo que
  hay que corregir.
