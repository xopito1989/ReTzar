# Descargas y actualizaciones

El botón **Descargas** de la pantalla inicial (en los menús HD) abre una pantalla
con contenidos que el juego baja e instala solo, repartidos en secciones:
**Gráficos**, **Interfaz**, **Mapas**, **Música** y **Mods de reglas**. Las dos
últimas están ya en la pantalla, pero todavía no hay nada que poner en ellas. *Cargar partida* sigue en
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

El botón redondo de abajo a la derecha mira si hay una versión más nueva del
juego. Si la hay, baja solo los archivos que cambian y ofrece reiniciar. Solo
puede cambiar los programas, los textos `.txt`, `ReTzar-extra.dat`,
`ReTzar-original.dat` y las carpetas `Interfaz DE`, `Musica`, `Sonidos` y
`Campaign`: nunca `ReTzar.dat`, las partidas guardadas ni las opciones. Windows
no deja borrar un programa en marcha, así que el viejo queda como
`*.retzar-anterior` y se borra al arrancar de nuevo.

## Dónde está la lista

`https://github.com/xopito1989/retzar/releases/download/descargas/catalogo.json`:
los adjuntos de la publicación (*release*) con la etiqueta `descargas`. Las
direcciones de la lista son relativas a ella misma. Para probar otra lista, un
archivo `descargas.json` junto al juego:

```json
{"catalogo": "http://localhost:8000/catalogo.json"}
```

Solo se admite `https`, salvo en `localhost`. `autoridad` puede llevar la
ruta de un archivo de certificados PEM propio.

## Preparar una publicación

`tools/descargas.py TRABAJO SALIDA` hace los ZIP, sus huellas y `catalogo.json`.
`TRABAJO/descargas.json` describe los contenidos y `TRABAJO/ReTzar` los contiene
en su sitio (`mods/…`, `Maps/….wmp`, `hd-packs/…`). Después se suben **todos** los
archivos de `SALIDA` a la publicación, el `catalogo.json` el último.

- Para cambiar un contenido, sube su `version`: el juego ofrecerá *Actualizar*.
- Con lo ya publicado: `--from` y la dirección de la lista. `TRABAJO` lleva entonces
  solo lo nuevo o cambiado y `SALIDA` solo lo que hay que subir.
- **Versión del juego**: sube `BUILD` en `src/downloads/update.rs`, compila para
  Windows y, con una carpeta `TRABAJO` vacía:

  ```sh
  tools/descargas.py TRABAJO SALIDA \
    --from https://github.com/xopito1989/retzar/releases/download/descargas/catalogo.json \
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
