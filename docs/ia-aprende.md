# El rival aprende de ti

En las partidas de **un jugador** la IA observa cómo juegas y te imita, dentro
de la misma partida y en las siguientes.

## Qué copia

- **El orden**: qué construyes, qué investigas, cuántos aldeanos creas y cuándo.
- **El ejército**: entrena los soldados que tú prefieres, en tu proporción. Si
  juega con otra civilización, usa los equivalentes de la suya.
- **La economía**: reparte sus aldeanos entre oro, piedra, comida y madera
  parecido a como lo haces tú.
- **Los ataques**: a qué hora atacas, con cuántos soldados y cada cuánto. Si no
  atacas nunca, no te espera más de 15 minutos.
- **Las torres**: levanta más si tú las usas.

Lo que haces en la partida en curso lo copia con retraso: 2 minutos en Fácil, 1
en Normal y medio en Difícil. Lo que recuerda de partidas anteriores lo hace a
tu ritmo en Normal, más despacio en Fácil y algo más deprisa en Difícil.

Lo demás (casas, campos, defensa) lo sigue decidiendo la IA original.

## Qué recuerda

Las 8 últimas partidas de más de 5 minutos, ganadas o perdidas, en el archivo
`aprendizaje.json`, junto a `settings.json`. Se guarda cada minuto y al acabar.
Cada rival sigue una de ellas; prefiere las de su civilización, las que ganaste
y las recientes. Si hay varios rivales, procuran seguir partidas distintas.

- **Para que olvide todo**, borra `aprendizaje.json`.
- **Para apagarlo**, Opciones > Juego > «El rival aprende de ti». Vale desde la
  próxima partida.
- Una partida con trucos no enseña nada.

## Dónde no actúa

- En las partidas en red y en las campañas.
- En un rival al que le elijas un comportamiento concreto (Guerra, Magia,
  Religión…): sigue el que le diste.

El rival sabe lo que haces aunque no te vea en el mapa: no usa exploradores para
aprender. No recibe recursos de regalo ni ve más mapa que antes.

## Para programadores

- `src/study.rs`: lo que se guarda. `src/gameplay/ai/mimic.rs`: observar e imitar.
- Lo aprendido viaja en `GameSetup::study`, y el estado, en la simulación: una
  repetición o una partida guardada siguen igual aunque el archivo cambie.
- Sin aprendizaje, la IA juega exactamente como antes.
- `retzar-arena --learn [--study archivo] [--teacher guion]` mide a la IA que
  aprende contra otra IA que hace de jugador.
