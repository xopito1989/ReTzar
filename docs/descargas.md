# Descargas y actualizaciones

El botón **Descargas** de la pantalla inicial (en los menús HD) abre una pantalla
con contenidos que el juego baja e instala solo, repartidos en secciones:
**Gráficos**, **Interfaz**, **Mapas** y **Música**. Se abre en la primera que tenga
algo. En Música todavía no hay nada que poner. *Cargar partida* sigue en
**Un jugador**.

- Una descarga se puede detener y continuar, aunque se cierre el juego: sigue
  desde donde se quedó. Se puede poner varias en espera.
- Cada archivo se comprueba con su huella SHA-256 antes de instalarlo. Si algo
  falla, lo que había se queda como estaba.
- Un pack HD o un mod se activa y desactiva ahí mismo; vale desde la próxima
  partida. Los mapas aparecen en *Un jugador* y en los de red.
- Solo se puede eliminar lo que instaló esta pantalla. Una carpeta puesta a mano
  nunca se toca ni se sobrescribe.

## Buscar actualizaciones

El botón redondo de abajo a la derecha del menú principal mira si hay una versión más nueva del
juego. Si la hay, baja solo los archivos que cambian y ofrece reiniciar. Solo
puede cambiar los programas, los textos `.txt`, `ReTzar-extra.dat`,
`ReTzar-original.dat` y las carpetas `Interfaz DE`, `Musica`, `Sonidos` y
`Campaign`: nunca `ReTzar.dat`, las partidas guardadas ni las opciones. Windows
no deja borrar un programa en marcha, así que el viejo queda como
`*.retzar-anterior` y se borra al arrancar de nuevo. Si la carpeta está protegida, el
juego se abre a sí mismo como administrador (`--install-update --root CARPETA`),
solo para poner los archivos en su sitio.

## Dónde está la lista

El juego prueba varias direcciones, en este orden, y usa la primera que tenga una
lista que se pueda leer:

1. La de `descargas.json`, junto al juego, si existe:
   `{"catalogo": "https://…/catalogo.json"}`. Las versiones 1 y 2 solo entienden
   esta forma de cambiar de sitio.
2. Las que dio la última lista leída (su campo `direcciones`). El juego las guarda
   en `descargas-direcciones.json`.
3. Las que lleva dentro el programa (`LISTS` en `src/downloads.rs`).

Las direcciones de los archivos son relativas a la lista: para mudarse basta con
copiarlo todo a otro sitio. Mientras el sitio viejo funcione, publica en él una
lista con `--address NUEVA --address VIEJA` y todos pasarán solos al nuevo. No
dejes en el viejo una lista anticuada: es la que verían si el nuevo falla.

Para probar en este ordenador, `catalogo` puede ser una ruta o una dirección
`http://localhost`; entonces no se usan las del programa.

Solo se admite `https`, salvo en `localhost`. `autoridad` puede llevar la
ruta de un archivo de certificados PEM propio.

## Preparar una publicación

`tools/descargas.py TRABAJO SALIDA` hace los ZIP, sus huellas y `catalogo.json`.
`TRABAJO/descargas.json` describe los contenidos y `TRABAJO/ReTzar` los contiene
en su sitio (`mods/…`, `Maps/….wmp`, `hd-packs/…`). Después se suben **todos** los
archivos de `SALIDA` al proyecto de GitLab, el `catalogo.json` el último. Desde la
web no admite más de 100 MB por archivo, y la lista tarda un minuto en renovarse.
Al lado de cada versión del juego va su código (`git archive`), como pide la GPL.

- Para cambiar un contenido, sube su `version`: el juego ofrecerá *Actualizar*.
- Con lo ya publicado: `--from` y la dirección de la lista. `TRABAJO` lleva entonces
  solo lo nuevo o cambiado y `SALIDA` solo lo que hay que subir.
- **Versión del juego**: sube `BUILD` en `src/downloads/update.rs`, compila para
  Windows y, con una carpeta `TRABAJO` vacía:

  ```sh
  tools/descargas.py TRABAJO SALIDA \
    --from https://gitlab.com/xopiko/tzar-descargas/-/raw/main/catalogo.json \
    --game CARPETA_DEL_JUEGO --build N \
    --game-file ReTzar.exe --game-file retzar-server.exe --game-file CAMBIOS.txt
  ```

  con un `--game-file` por cada archivo que cambie. El repositorio es público: lo
  que se suba lo puede bajar cualquiera.
- `retzar-tools --crea-mappa FILE.wmp …` hace un mapa del generador para repartir.

## Mods pequeños

Una carpeta en `mods` con un `mod.ini`. Solo cambian lo que se dibuja, así que no
afectan a la partida ni hace falta que los demás los tengan para jugar en red:

```ini
[trees]
scale = 0.5        ; tamaño de los árboles, de 0.25 a 1

[idle]
mark = marca.png   ; marca sobre los campesinos parados, al doble de tamaño
```

Un árbol se sigue eligiendo por su casilla y tapa el paso igual que antes. Los
mods funcionan juntos y con un pack HD.
