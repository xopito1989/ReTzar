# Menús «Tzar Definitive Edition HD»

## Dónde van los archivos

La carpeta `Interfaz DE` va al lado del programa (`ReTzar` o `ReTzar.exe`), junto
a `ReTzar.dat`. Contiene los fondos y, en `piezas`, los botones, las luces y las
barras. Si falta la carpeta o alguno de sus archivos, el juego sale con los menús
originales.

## Volver a los menús originales

Opciones > Pantalla > Menús > Originales. El cambio se nota al momento y se puede
deshacer igual, con «Definitive Edition».

Los originales miden 800x600. Con «Menús originales a tamaño de pantalla», justo
debajo, crecen hasta el alto de la pantalla sin deformarse. Sin esa opción solo
crecen de un factor entero: a 1920x1080 se quedan en 800x600.

Las opciones, las estadísticas y las ventanas de guardar y cargar que se abren
dentro de una partida siguen el mismo ajuste. También las de **rendirse**,
**salir**, **has ganado**, **has sido derrotado**, **diplomacia**, **tributos** y
**mensaje**, que salen de la carpeta `Interfaz DE/ventanas`. Si falta esa
carpeta, o en chino, esas ventanas son las originales.

Las de las misiones y la espera de una partida en red también: el **relato**, un
libro que llena la pantalla, los **objetivos**, el **mensaje**, las
**conversaciones** (una ventana en lugar de los bocadillos, con lo último que se
dijo encima de las respuestas) y **esperar a los jugadores**. Necesitan `libro`,
`misiones`, `nota`, `dialogo` y `espera` (`.jpg`), con `boton_misiones`,
`flecha_izquierda`, `flecha_derecha`, `boton_nota` y `boton_espera` (`.png`), en
esa misma carpeta. Si falta alguno, solo esas cinco son las originales.

El resto de la interfaz de
la partida es siempre la original.

## Pantalla completa y ventana

Opciones > Pantalla > Pantalla completa. Los menús están dibujados para 1920 × 1080
y se adaptan a cualquier tamaño sin deformarse. Alt + Intro también cambia entre
ventana y pantalla completa.

## Cambiar un dibujo

Los fondos son archivos JPG de 2560 × 1440 (16:9) y las piezas, PNG con
transparencia. Se pueden cambiar por otros con el mismo nombre. Los textos no van
en las imágenes: los escribe el juego en el idioma elegido.

| Archivo | Pantalla |
| --- | --- |
| `intro.jpg` | Intro, después de los vídeos |
| `principal.jpg` | Menú principal y salir |
| `un_jugador.jpg` | Un jugador |
| `campana.jpg` | Campañas |
| `mapas.jpg` | Elección de mapa |
| `ajustes.jpg` | Ajustes de la partida y mapa y reglas de la sala |
| `multijugador.jpg` | Multijugador |
| `sala.jpg` | Sala de una partida en red |
| `cargar.jpg` | Cargar partida |
| `opciones.jpg` | Opciones y créditos |
| `carga1.jpg`, `carga2.jpg`, `carga3.jpg` | Pantallas de carga |
| `mapa_aleatorio.jpg` | Dibujo de un mapa aleatorio |
| `ventanas/` | Ventanas de la partida, con sus botones e iconos |

## El icono

En Windows va dentro de `ReTzar.exe`. En Linux un programa no puede llevar icono,
así que el juego lo pone cada vez que se abre: crea
`~/.local/share/applications/retzar.desktop` y
`~/.local/share/icons/hicolor/256x256/apps/retzar.png`, que apuntan a la copia
abierta. Para quitarlo de las aplicaciones, borra esos dos archivos.

Los dibujos son `tools/tzar.ico` y `tools/retzar.png`. Por debajo de 48 píxeles se
usa solo la corona, porque las letras no se leen.
