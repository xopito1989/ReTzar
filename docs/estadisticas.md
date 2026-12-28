# El MVP de las estadísticas

En las estadísticas del final, la corona marca al **MVP**: el jugador que mejor
ha hecho las dos cosas, economía y guerra. Puede ser alguien que ha perdido.
Solo hay uno, y sale en cualquier partida de dos reinos o más.

## Cómo se calcula

Cada reino tiene una nota de 0 a 100. La mitad es de economía y la otra mitad,
militar. En cada apartado, el mejor de la partida se lleva todos los puntos y
los demás, los que les tocan en proporción: quien recoge la mitad que el que
más, se lleva la mitad.

| Mitad | Apartado | Puntos de su mitad |
| --- | --- | --- |
| Economía | Recursos recogidos, con el oro del comercio | 60 |
| Economía | Campesinos que llegó a tener a la vez | 20 |
| Economía | Tecnologías investigadas | 20 |
| Militar | Bajas causadas, menos cuantas más unidades perdió | 50 |
| Militar | Edificios destruidos | 25 |
| Militar | Unidades militares creadas o contratadas | 25 |

- Las bajas valen `causadas × causadas ÷ (causadas + perdidas)`. Con 40 bajas
  sin perder a nadie se saca más que con 50 perdiendo 200.
- El oro del cambio de la taberna no cuenta, porque los recursos que diste por
  él ya contaron al recogerlos. El daño tampoco, porque es el de esas mismas
  bajas.
- Si nadie hizo nada en un apartado, sus puntos pasan a los otros de su mitad.
  Si nadie hizo nada en toda una mitad, decide la otra.

## Si hay empate

Se mira esto, por orden, hasta que uno gane:

1. la mejor nota en su mitad más floja,
2. el daño causado,
3. la puntuación del juego,
4. haber ganado la partida,
5. el número de jugador más bajo.

La cuenta se hace con números enteros a partir de las estadísticas, así que
todos los ordenadores señalan al mismo jugador.
