//! The six missions.
use crate::kit::T::{Do, Pick, Say};
use crate::kit::*;
use retzar::{
    Result,
    assets::GameAssets,
    script::{Event, any},
};

type Made = Result<(String, Vec<u8>)>;
pub const ALL: [fn(&GameAssets) -> Made; 6] = [first, second, third, fourth, fifth, sixth];

pub const DESCRIPTION: &str = "El clan TH

Todo empezó una tarde cualquiera en HastaJuego. Rey Paco quería formar un clan, PsiKosnake no lo tenía claro y Maxi buscaba un nombre.

Seis misiones para un jugador: del primer martillo al reencuentro, muchos años después. No fueron el clan más fuerte ni el más famoso. Fueron amigos.
";

const M1: &str = "1 Una tarde cualquiera";
const M2: &str = "2 Noche tras noche";
const M3: &str = "3 Dos nombres parecidos";
const M4: &str = "4 El largo camino";
const M5: &str = "5 Entre gigantes";
const M6: &str = "6 El reencuentro";

// The ground of the meadows (`GRASS`, `SUMMER`).
const WATER: u8 = 0;
const DIRT: u8 = 1;
const GRASS: u8 = 2;
const GRASS_TWO: u8 = 5;

/// A hero as strong as the mission needs: `step` 0 to 5.
fn hero(name: &'static str, step: u16) -> Hero {
    let (subtitle, class, civ, health, attack, defence) = match name {
        "Rey Paco" => ("El del martillo", "maceman", 1, 290, 15, 4),
        "PsiKosnake" => ("La sombra", "ninja", 3, 190, 17, 4),
        "Maxi" => ("El que puso el nombre", "pikeman", 1, 250, 14, 6),
        "AKS" => ("El arquero", "longbowman", 1, 150, 11, 2),
        "Aksha" => ("La Dama", "mage", 1, 200, 12, 4),
        "Rommel" => ("El muro", "knight", 1, 280, 17, 7),
        "Conan" => ("El de la espada", "crusader", 1, 300, 18, 6),
        "Rodaran" => ("El jinete", "horse_archer", 2, 200, 13, 4),
        "AmigosFor" => ("El que siempre vuelve", "jihad_warrior", 2, 220, 17, 4),
        _ => unreachable!("{name}"),
    };
    Hero {
        name,
        subtitle,
        class,
        civ,
        health: health + 30 * step,
        attack: attack + 2 * step,
        defence: defence + step / 2,
    }
}

// 1 -----------------------------------------------------------------------

/// Paco finds PsiKosnake at the inn and Maxi besieged at the forge; the
/// three take the old beacon back and the clan gets its name.
fn first(assets: &GameAssets) -> Made {
    let mut m = Map::new(
        assets,
        M1,
        "Una tarde cualquiera",
        "Rey Paco quiere formar un clan. Primero hay que encontrar a los amigos.",
        96,
        "grass",
        GRASS,
    )?;
    m.kingdom(1, "TH", 1, None, [200, 200, 200, 200]);
    m.kingdom(2, "Los Drugo", 1, Some(1), [0; 4]);
    m.kingdom(3, "HastaJuego", 1, Some(1), [0; 4]);
    m.relation(1, 3, ALLY);
    m.relation(2, 3, PEACE);

    m.patches(GRASS_TWO, 14);
    // The river, with two fords.
    m.strip(
        &[(50., 0.), (46., 22.), (54., 44.), (50., 70.), (58., 95.)],
        2.6,
        WATER,
    );
    m.strip(&[(43., 52.), (62., 52.)], 2.4, DIRT);
    m.strip(&[(38., 18.), (56., 18.)], 2., DIRT);
    m.strip(&[(8., 84.), (22., 66.), (43., 52.)], 1.5, DIRT);
    m.strip(&[(62., 52.), (76., 60.), (80., 34.), (78., 16.)], 1.5, DIRT);
    m.strip(&[(22., 66.), (18., 40.), (38., 18.)], 1.2, DIRT);

    let paco = m.hero(&hero("Rey Paco", 0), 1, 9, 84);
    // The village.
    let inn = m.put("tavern", 3, 1, 22, 58);
    for (x, y) in [(12, 62), (13, 70), (30, 70), (31, 62), (24, 74)] {
        m.put("house", 3, 1, x, y);
    }
    m.put("market", 3, 1, 10, 50);
    for (x, y) in [(18, 68), (27, 66), (16, 60), (28, 57), (20, 74)] {
        m.put("peon", 3, 1, x, y);
    }
    m.group(3, "cow", 0, 0, 34, 76);
    let (ix, iy) = m.at(inn);
    let psi = m.hero(&hero("PsiKosnake", 0), 3, ix + 2, iy + 7);

    // The wood cutters, held by a few Drugo in the north-west.
    let cutters = m.group(3, "archer", 3, 1, 20, 14);
    let gaolers = m.group(4, "footman", 2, 1, 24, 18);
    m.put("lumber", 3, 1, 14, 10);

    // The forge, across the river.
    let forge = m.put("blacksmith", 3, 1, 78, 62);
    let (fx, fy) = m.at(forge);
    let maxi = m.hero(&hero("Maxi", 0), 3, fx - 2, fy - 2);
    let mut siege = m.group(5, "footman", 2, 1, 68, 60);
    siege.extend(m.group(2, "archer", 2, 1, 66, 63));

    // The beacon.
    let beacon = m.put("tower_stone", 0, 1, 78, 12);
    let (bx, by) = m.at(beacon);
    let mut garrison = m.group(3, "footman", 2, 1, bx - 2, by + 7);
    garrison.extend(m.group(2, "archer", 2, 1, bx + 3, by + 5));
    let captain = m.put("maceman", 2, 1, bx, by + 8);
    garrison.push(captain);
    let road = m.group(2, "footman", 2, 1, 79, 38);

    let three = [paco, psi, maxi];
    m.only_scripts();
    m.near("con_psi", &[paco], psi, 4);
    m.dead("cazadores_libres", &gaolers);
    m.inside("en_la_forja", &[paco, psi], 68, 58, 9);
    m.dead("forja_libre", &siege);
    m.dead("faro_libre", &garrison);
    m.near("en_el_faro", &three, beacon, 5);
    m.mourn(&[(paco, "Rey Paco"), (psi, "PsiKosnake"), (maxi, "Maxi")]);
    m.inn(inn, &three);

    m.conversation(
        "Taberna",
        vec![
            Say(paco, "¡Psi! Sabía que te encontraría en la taberna."),
            Say(psi, "¿Y dónde iba a estar? Hoy hay tres partidas empezadas y ninguna silla libre."),
            Say(paco, "Llevo toda la tarde dándole vueltas a una cosa. Siempre jugamos los mismos, cada uno por su lado. ¿Y si montamos un clan?"),
            Say(psi, "Un clan... Los clanes tienen normas, uniformes y un jefe que grita."),
            Pick(
                paco,
                vec![
                    (
                        "Aquí no va a gritar nadie. Es para jugar juntos.",
                        "$tono=1",
                        vec![Say(psi, "Eso ya me suena mejor. Cuenta conmigo.")],
                    ),
                    (
                        "Bueno, yo grito un poco. Pero con cariño.",
                        "$tono=2",
                        vec![Say(psi, "Me lo temía. Venga, me apunto antes de arrepentirme.")],
                    ),
                ],
            ),
            Say(psi, "Maxi salió hacia la forja, al otro lado del río, y no ha vuelto. Los Drugo andan por allí."),
            Say(paco, "Entonces ya tenemos la primera misión del clan. Vamos a por Maxi."),
            Do("$psi=1"),
        ],
    );
    m.conversation(
        "Forja",
        vec![
            Say(
                maxi,
                "¡Por fin! Vine a por un martillo y me encontré con media tropa en la puerta.",
            ),
            Say(paco, "¿Media tropa por un martillo?"),
            Say(
                maxi,
                "Es un buen martillo. Lo he forjado yo. ¿Para qué me buscabais?",
            ),
            Say(
                psi,
                "Paco quiere montar un clan. Ya somos dos. Tres, si dejas de mirar el martillo.",
            ),
            Say(maxi, "Hecho. ¿Y cómo nos llamamos?"),
            Pick(
                paco,
                vec![
                    (
                        "Los Invencibles de la Tarde.",
                        "",
                        vec![Say(
                            psi,
                            "Perderemos la primera partida y se reirán de nosotros un mes.",
                        )],
                    ),
                    (
                        "La Mesa del Fondo.",
                        "",
                        vec![Say(psi, "Eso es donde nos sentamos, no un nombre.")],
                    ),
                ],
            ),
            Say(
                maxi,
                "Mirad lo que tengo en la mano. El dios del martillo, el del trueno: Thor.",
            ),
            Say(psi, "Es largo para gritarlo en mitad de una batalla."),
            Say(paco, "Pues lo dejamos en dos letras. TH."),
            Say(
                maxi,
                "TH. Me gusta. Hay que encender el viejo faro, que se entere todo HastaJuego.",
            ),
            Do("$nombre=1"),
        ],
    );
    m.conversation(
        "Faro",
        vec![
            Say(
                maxi,
                "Ya está encendido. Se tiene que ver desde la otra punta del reino.",
            ),
            Say(
                psi,
                "Tres amigos y un martillo. Los he visto empezar con menos.",
            ),
            Say(paco, "Nadie nos conoce todavía. Mejor. Así no hay prisa."),
            Do("$fin=1"),
        ],
    );

    m.rule(
        "inicio",
        "1",
        &[
            m.only_scripts(),
            m.set("@settime(17)"),
            m.look(12, 80),
            m.story("HastaJuego es un pueblo pequeño donde siempre hay alguien dispuesto a echar una partida. El Tzar está de moda y las mesas de la taberna no se vacían nunca.\n\nUna tarde cualquiera, un jugador al que todos llaman Rey Paco cruza el puente con una idea en la cabeza: formar un clan.\n\nNo busca gloria. Busca a sus amigos."),
            m.quest("q_psi", "Encuentra a PsiKosnake en la taberna de HastaJuego."),
            m.message("Consejo", "Sigue el camino de tierra hasta el pueblo.\n\nLos héroes se curan solos si descansan junto a la taberna. Si cae uno de los tres amigos, la misión se pierde."),
        ],
    );
    m.rule("habla_psi", "con_psi", &[m.talk("Taberna")]);
    m.rule(
        "se_une_psi",
        "$psi==1",
        &[
            m.give(&[psi], 1),
            m.done("q_psi"),
            m.quest("q_maxi", "Cruza el río por el vado del este y rescata a Maxi en la forja."),
            m.quest("q_cazadores", "Opcional: los Drugo retienen a unos cazadores en el aserradero del noroeste. Si los liberas, lucharán a tu lado."),
            m.reveal(fx, fy, 6, 6000),
            m.chat("PsiKosnake se une al clan."),
        ],
    );
    m.rule(
        "cazadores",
        "cazadores_libres",
        &[
            m.give(&cutters, 1),
            m.set("$cazadores=1"),
            m.done("q_cazadores"),
            m.chat("Los cazadores del aserradero se unen a vosotros."),
        ],
    );
    m.rule(
        "ve_forja",
        "en_la_forja && !forja_libre",
        &[m.chat("Maxi: ¡Aquí! ¡Por el lado del horno, que es donde menos hay!")],
    );
    m.rule(
        "habla_maxi",
        "forja_libre && $psi==1",
        &[m.wait(1500), m.talk("Forja")],
    );
    m.rule(
        "se_une_maxi",
        "$nombre==1",
        &[
            m.give(&[maxi], 1),
            m.property(&three, "$health=$maxhealth"),
            m.done("q_maxi"),
            m.quest(
                "q_faro",
                "Recupera el viejo faro del norte y llega hasta él con los tuyos.",
            ),
            m.reveal(bx, by + 4, 7, 6000),
            m.chat("Ha nacido el clan TH."),
        ],
    );
    m.rule(
        "enciende",
        "$nombre==1 && faro_libre && en_el_faro",
        &[
            m.give(&[beacon], 1),
            m.done("q_faro"),
            m.set("@settime(23)"),
            m.wait(1500),
            m.talk("Faro"),
        ],
    );
    m.rule(
        "fin",
        "$fin==1",
        &[
            m.wait(1500),
            m.story("Aquella noche el faro de HastaJuego volvió a brillar.\n\nAlgunos lo vieron y se encogieron de hombros. Otros se acercaron a preguntar. Y los Drugo, que llevaban meses haciendo lo que querían, apuntaron dos letras en su lista de problemas.\n\nTH."),
            m.next(M2),
        ],
    );
    let _ = (road, captain);
    m.woods(34);
    m.finish(
        paco,
        &[(ix, iy + 7), (fx - 3, fy), (bx - 2, by + 5), (22, 16)],
    )
}

// 2 -----------------------------------------------------------------------

/// Five nights against the Drugo; AKS and Aksha come to the clan.
fn second(assets: &GameAssets) -> Made {
    let mut m = Map::new(
        assets,
        M2,
        "Noche tras noche",
        "Los Drugo quieren apagar el faro. Aguanta cinco noches en HastaJuego.",
        96,
        "summer",
        GRASS,
    )?;
    m.kingdom(1, "TH", 1, None, [900, 700, 1200, 900]);
    m.kingdom(2, "Los Drugo", 1, Some(1), [0; 4]);
    m.kingdom(3, "HastaJuego", 1, Some(1), [0; 4]);
    m.relation(1, 3, ALLY);
    m.relation(2, 3, PEACE);

    m.patches(GRASS_TWO, 12);
    m.blob(16., 80., 8., WATER);
    m.blob(24., 84., 6., WATER);
    m.strip(&[(48., 2.), (47., 30.), (48., 48.)], 2.4, DIRT);
    m.strip(&[(93., 50.), (70., 52.), (48., 48.)], 2.8, DIRT);
    m.strip(&[(3., 40.), (25., 46.), (48., 48.)], 2.4, DIRT);
    m.clearing(48., 48., 17.);

    let inn = m.put("tavern", 1, 1, 46, 45);
    let (ix, iy) = m.at(inn);
    m.put("barrack", 1, 1, 56, 40);
    m.put("storage", 1, 1, 37, 50);
    m.put("lumber", 1, 1, 34, 58);
    m.put("farm", 1, 1, 54, 56);
    m.put("blacksmith", 1, 1, 38, 38);
    for (x, y) in [(46, 60), (51, 63), (41, 63), (60, 50), (60, 62), (34, 44)] {
        m.put("house", 1, 1, x, y);
    }
    for (x, y) in [(47, 32), (64, 46), (30, 41)] {
        m.put("tower_wood", 1, 1, x, y);
    }
    m.mine("res_gold", 30, 52, 6000);
    m.mine("res_stone", 44, 68, 6000);
    m.group(8, "peon", 1, 1, 42, 55);
    let three = [
        m.hero(&hero("Rey Paco", 1), 1, 50, 37),
        m.hero(&hero("PsiKosnake", 1), 1, 54, 36),
        m.hero(&hero("Maxi", 1), 1, 46, 37),
    ];
    let [paco, psi, maxi] = three;
    m.group(8, "footman", 1, 1, 49, 34);
    m.group(5, "archer", 1, 1, 49, 39);

    // They come later, by the west and the south.
    let aks = m.hero(&hero("AKS", 1), 1, 8, 42);
    let aksha = m.hero(&hero("Aksha", 1), 1, 60, 90);
    let escort = m.group(4, "archer", 1, 1, 62, 90);
    m.hide(aks);
    m.hide(aksha);
    for &e in &escort {
        m.hide(e);
    }
    m.strip(&[(60., 92.), (56., 76.), (50., 66.)], 1.5, DIRT);

    m.dead("taberna_cae", &[inn]);
    m.event("quedan", Event::Exists(units(2, any::UNIT, "1")));
    m.mourn(&[(paco, "Rey Paco"), (psi, "PsiKosnake"), (maxi, "Maxi")]);
    m.dead("aks_cae", &[aks]);
    m.dead("aksha_cae", &[aksha]);
    m.near("llega_aks", &[aks], inn, 9);
    m.near("llega_aksha", &[aksha], inn, 10);
    m.inn(inn, &[paco, psi, maxi, aks, aksha]);

    m.conversation(
        "Cubre",
        vec![
            Say(
                paco,
                "Maxi, el flanco derecho es tuyo. Psi, conmigo en el camino del norte.",
            ),
            Say(
                maxi,
                "Voy. Aunque con ocho campesinos y un granjero no sé si esto es un ejército.",
            ),
            Say(psi, "El granjero pega fuerte. Lo he visto con el azadón."),
        ],
    );
    m.conversation(
        "LlegaAKS",
        vec![
            Say(aks, "¿Es aquí donde se juega todas las noches?"),
            Say(
                paco,
                "Aquí mismo. Buen arco. Coge sitio, que esta noche viene gente.",
            ),
            Say(
                aks,
                "Aviso: a mí los clanes ni fu ni fa. Yo vengo a pasar el rato.",
            ),
            Pick(
                paco,
                vec![
                    (
                        "Perfecto, porque es justo lo que hacemos.",
                        "",
                        vec![Say(
                            aks,
                            "Siempre los mismos compañeros y sin líos. Vale, eso sí me gusta.",
                        )],
                    ),
                    (
                        "Quédate esta noche y mañana decides.",
                        "",
                        vec![Say(aks, "Una noche. Que luego me conozco y me quedo años.")],
                    ),
                ],
            ),
            Do("$aks=1"),
        ],
    );
    m.conversation(
        "LlegaAksha",
        vec![
            Say(aksha, "Busco a Rey Paco. Me han dicho que tiene un faro, un martillo y muy poca gente."),
            Say(paco, "Las tres cosas son verdad. ¿Y tú eres...?"),
            Say(aksha, "Aksha. Traigo cuatro arqueras y varias ideas sobre dónde habéis puesto las torres."),
            Say(aks, "¿AKS? Ese soy yo."),
            Say(aksha, "Aksha. Con hache y con a."),
            Say(psi, "Esto va a dar problemas."),
            Do("$aksha=1"),
        ],
    );
    m.conversation(
        "Amanece",
        vec![
            Say(maxi, "¿Ya está? ¿No vienen más?"),
            Say(aks, "Pues se me ha hecho corto."),
            Say(paco, "¿Eso quiere decir que te quedas?"),
            Say(aks, "Una noche más. Y luego ya veremos."),
            Do("$fin=1"),
        ],
    );

    m.rule(
        "inicio",
        "1",
        &[
            m.only_scripts(),
            m.set("@settime(20); @setpoplimit(1,70)"),
            m.look(49, 42),
            m.story("Desde que se encendió el faro, los TH juegan todas las noches contra quien haya.\n\nLos Drugo han decidido que ya está bien. Vendrán a apagarlo, y no será una sola vez: durante cinco noches bajarán por los caminos hasta la taberna de HastaJuego.\n\nEl clan tiene tres miembros. Hace falta más gente."),
            m.quest("q_noches", "Aguanta las cinco noches. La taberna de HastaJuego no puede caer."),
            m.message("Consejo", "Los ataques llegan por el oeste, el norte y el este, cada dos minutos y pico.\n\nEntrena soldados en el cuartel, pon a trabajar a los campesinos y cura a los héroes junto a la taberna entre noche y noche."),
            m.clock("reloj"),
            m.talk("Cubre"),
        ],
    );
    let night = |n: u32, at: u32, words: &str, spawns: Vec<String>| {
        let mut a = vec![m.set("@settime(22)"), m.chat(words)];
        a.extend(spawns);
        a.push(m.wait(1000));
        a.push(m.march_all(2, ix, iy + 5));
        a.push(m.set(&format!("$noche={n}")));
        m.rule(&format!("noche{n}"), &format!("reloj>={at}"), &a);
    };
    night(
        1,
        120_000,
        "Primera noche: los Drugo llegan por el oeste.",
        vec![m.spawn("4+$difficulty", "footman", 2, 1, 5, 40)],
    );
    night(
        2,
        250_000,
        "Segunda noche: vienen por el camino del norte.",
        vec![
            m.spawn("4+$difficulty", "footman", 2, 1, 48, 5),
            m.spawn("2+$difficulty", "archer", 2, 1, 48, 4),
        ],
    );
    night(
        3,
        390_000,
        "Tercera noche: lanceros por el este.",
        vec![
            m.spawn("4+$difficulty", "pikeman", 2, 1, 90, 50),
            m.spawn("2+$difficulty", "archer", 2, 1, 91, 50),
        ],
    );
    night(
        4,
        540_000,
        "Cuarta noche: atacan por dos lados a la vez.",
        vec![
            m.spawn("5+$difficulty", "footman", 2, 1, 5, 40),
            m.spawn("2+$difficulty", "maceman", 2, 1, 48, 5),
            m.spawn("2+$difficulty", "archer", 2, 1, 48, 5),
        ],
    );
    night(
        5,
        700_000,
        "Quinta noche: han traído catapultas. ¡No dejéis que se acerquen!",
        vec![
            m.spawn("2", "catapult", 2, 1, 90, 50),
            m.spawn("4+$difficulty", "footman", 2, 1, 88, 51),
            m.spawn("3+$difficulty", "maceman", 2, 1, 48, 5),
            m.spawn("3+$difficulty", "archer", 2, 1, 5, 40),
        ],
    );
    // Those left behind are called again now and then.
    m.rule(
        "insisten",
        "quedan",
        &[m.keep(), m.wait(25_000), m.march_all(2, ix, iy + 5)],
    );
    m.rule(
        "rezagados",
        "reloj>=820000 && quedan",
        &[
            m.reveal(76, 48, 9, 30_000),
            m.message("Los últimos", "Todavía quedan Drugo cerca de la aldea, casi seguro con las catapultas, en el camino del este.\n\nSalid a por ellos antes de que amanezca."),
        ],
    );
    m.rule(
        "viene_aks",
        "reloj>=175000",
        &[
            m.appear(&[aks]),
            m.wait(500),
            m.set("$aks_fuera=1"),
            m.march(&[aks], ix - 2, iy + 6),
            m.chat("Un arquero se acerca por el camino del oeste."),
        ],
    );
    m.rule(
        "habla_aks",
        "llega_aks",
        &[
            m.talk("LlegaAKS"),
            m.chat("AKS se une al clan. De momento."),
        ],
    );
    m.rule(
        "viene_aksha",
        "reloj>=460000",
        &[
            m.appear(&[aksha]),
            m.appear(&escort),
            m.wait(500),
            m.set("$aksha_fuera=1"),
            m.march(&[aksha], ix, iy + 7),
            m.march(&escort, ix + 2, iy + 8),
            m.chat("Una dama y sus arqueras llegan desde el sur."),
        ],
    );
    m.rule(
        "habla_aksha",
        "llega_aksha",
        &[m.talk("LlegaAksha"), m.chat("Aksha se une al clan.")],
    );
    m.rule(
        "cae_aks",
        "$aks_fuera==1 && aks_cae",
        &[m.lose("AKS ha caído. Venía a pasar el rato y no hemos sabido cubrirle.")],
    );
    m.rule(
        "cae_aksha",
        "$aksha_fuera==1 && aksha_cae",
        &[m.lose("Aksha ha caído. El clan no será el mismo sin ella.")],
    );
    m.rule(
        "cae_taberna",
        "taberna_cae",
        &[m.lose("La taberna de HastaJuego ha ardido, y con ella todas las partidas a medias.")],
    );
    m.rule(
        "amanece",
        "$noche==5 && !quedan && $aksha==1 && $aks==1",
        &[
            m.done("q_noches"),
            m.set("@settime(7)"),
            m.wait(2500),
            m.talk("Amanece"),
        ],
    );
    m.rule(
        "fin",
        "$fin==1",
        &[
            m.wait(1000),
            m.story("Los Drugo se fueron por donde habían venido.\n\nEl clan ya tenía cinco sillas en la mesa. Ganaban unas partidas, perdían otras y casi nunca iban a torneos. Se divertían, que era de lo que se trataba.\n\nSolo había un pequeño problema: nadie en todo HastaJuego era capaz de distinguir a AKS de Aksha. Ni siquiera los Drugo."),
            m.next(M3),
        ],
    );
    m.woods(38);
    m.finish(paco, &[(5, 40), (48, 5), (90, 50), (60, 90)])
}

// 3 -----------------------------------------------------------------------

/// The Drugo meant to take Aksha and took AKS; she and PsiKosnake go to
/// the desert to fetch him, by wits or by force.
fn third(assets: &GameAssets) -> Made {
    const SAND: u8 = 1;
    const SAND_TWO: u8 = 2;
    const ROAD: u8 = 3;
    const OASIS: u8 = 5;
    let mut m = Map::new(
        assets,
        M3,
        "Dos nombres parecidos",
        "Los Drugo querían capturar a Aksha y se han llevado a AKS. Entra en su campamento y sácalo de allí.",
        96,
        "desert",
        SAND,
    )?;
    m.kingdom(1, "TH", 1, None, [0; 4]);
    m.kingdom(2, "Los Drugo", 2, Some(1), [0; 4]);
    m.kingdom(3, "Los centinelas", 2, Some(1), [0; 4]);
    m.kingdom(4, "El oasis", 2, Some(1), [0; 4]);
    m.relation(1, 3, NEUTRAL);
    m.relation(1, 4, ALLY);
    m.relation(2, 3, ALLY);
    m.relation(2, 4, PEACE);
    m.relation(3, 4, PEACE);

    m.patches(SAND_TWO, 18);
    m.blob(18., 78., 7., OASIS);
    m.blob(18., 79., 3.5, WATER);
    m.blob(80., 84., 8., OASIS);
    m.blob(84., 86., 4., WATER);
    m.strip(&[(22., 70.), (36., 56.), (48., 46.), (52., 34.)], 1.6, ROAD);
    m.strip(&[(52., 34.), (72., 50.), (78., 76.)], 1.6, ROAD);
    m.blob(52., 22., 13., SAND_TWO);
    m.clearing(52., 21., 15.);

    let inn = m.put("tavern", 4, 2, 10, 68);
    m.put("house", 4, 2, 24, 84);
    m.put("house", 4, 2, 8, 84);
    m.group(3, "peon", 4, 2, 22, 74);
    let aksha = m.hero(&hero("Aksha", 2), 1, 24, 68);
    let psi = m.hero(&hero("PsiKosnake", 2), 1, 22, 67);

    // The camp: a palisade with a gap to the south, where the sentries
    // stand, and another, forgotten, to the north-west.
    for x in 38..=66 {
        if !(50..=54).contains(&x) {
            m.put("wall_wood", 2, 2, x, 34);
        }
    }
    for x in 39..66 {
        m.put("wall_wood", 2, 2, x, 8);
    }
    for y in 8..34 {
        if !(13..=15).contains(&y) {
            m.put("wall_wood", 2, 2, 38, y);
        }
        m.put("wall_wood", 2, 2, 66, y);
    }
    let sentries = m.group(4, "pikeman", 3, 2, 52, 36);
    m.put("barrack", 2, 2, 57, 10);
    m.put("house", 2, 2, 43, 24);
    m.put("house", 2, 2, 58, 26);
    m.put("house", 2, 2, 43, 10);
    let aks = m.hero(&hero("AKS", 2), 4, 51, 14);
    m.lock(aks);
    let warders = m.group(3, "footman", 2, 2, 51, 17);
    m.group(4, "footman", 2, 2, 53, 26);
    m.group(3, "archer", 2, 2, 47, 28);
    m.group(3, "footman", 2, 2, 61, 20);
    let round = m.group(3, "archer", 2, 2, 63, 44);
    m.group(2, "bear", 2, 1, 24, 18);

    // Paco and Maxi wait at the second oasis.
    let paco = m.hero(&hero("Rey Paco", 2), 4, 78, 80);
    let maxi = m.hero(&hero("Maxi", 2), 4, 81, 78);
    m.group(4, "archer", 4, 1, 76, 82);

    m.inside("en_la_puerta", &[aksha, psi], 52, 38, 4);
    m.inside("por_detras", &[aksha, psi], 40, 14, 3);
    m.dead("sin_guardias", &warders);
    m.near("con_aks", &[aksha, psi], aks, 3);
    m.near("aks_a_salvo", &[aks], paco, 6);
    m.near("aksha_a_salvo", &[aksha], paco, 6);
    m.near("psi_a_salvo", &[psi], paco, 6);
    m.mourn(&[(aksha, "Aksha"), (psi, "PsiKosnake"), (aks, "AKS")]);
    m.inn(inn, &[aksha, psi, aks]);

    m.conversation(
        "Plan",
        vec![
            Say(psi, "A ver si lo he entendido. Venían a por ti."),
            Say(aksha, "A por mí. Preguntaron por «la jefa de las torres, esa tal Aks»."),
            Say(psi, "Y AKS levantó la mano."),
            Say(aksha, "AKS levantó la mano."),
            Say(psi, "Están en un campamento al norte. En la puerta hay centinelas, aunque he visto un hueco en la empalizada por el noroeste."),
            Say(aksha, "Por la puerta o por detrás, me da igual. No nos vamos sin él."),
        ],
    );
    m.conversation(
        "Puerta",
        vec![
            Say(sentries[0], "¡Alto! ¿Quién va?"),
            Pick(
                aksha,
                vec![
                    (
                        "Soy Aksha. Tenéis a la persona equivocada.",
                        "$puerta=2",
                        vec![Say(sentries[0], "¿Aksha? Entonces, ¿a quién hemos...? ¡A las armas!")],
                    ),
                    (
                        "Vengo a relevar a los de la prisión.",
                        "$puerta=1",
                        vec![
                            Say(sentries[0], "Ya era hora. El prisionero no para de preguntar si alguien quiere jugar una partida."),
                            Say(psi, "Sí. Es él."),
                        ],
                    ),
                    (
                        "Traigo la cena.",
                        "$puerta=1",
                        vec![Say(sentries[0], "¡La cena! Pasad, pasad. Los del patio que se esperen, que nosotros llevamos aquí desde el alba.")],
                    ),
                ],
            ),
        ],
    );
    m.conversation(
        "Prision",
        vec![
            Say(
                aks,
                "Habéis tardado. Les he ganado cuatro partidas y ya no quieren jugar más.",
            ),
            Say(aksha, "¿Se puede saber por qué levantaste la mano?"),
            Say(aks, "Preguntaron por Aks. ¿Qué querías que hiciera?"),
            Say(
                psi,
                "Discutidlo corriendo. Paco y Maxi esperan en el oasis del sureste.",
            ),
            Do("$libre=1"),
        ],
    );
    m.conversation(
        "Oasis",
        vec![
            Say(paco, "¡Los tres enteros! ¿Qué tal el desierto?"),
            Say(aks, "Mucha arena y poca conversación."),
            Say(
                maxi,
                "He estado pensando. ¿Y si uno de los dos se cambia el nombre?",
            ),
            Say(aksha, "No."),
            Say(aks, "Ni hablar."),
            Say(
                paco,
                "Pues ya está. Quien quiera a uno, que cargue con los dos.",
            ),
            Do("$fin=1"),
        ],
    );

    m.rule(
        "inicio",
        "1",
        &[
            m.only_scripts(),
            m.set("@settime(4)"),
            m.look(24, 66),
            m.story("Ocurrió de madrugada. Un grupo de Drugo entró en HastaJuego con una orden muy clara: llevarse a Aksha, la que había recolocado las torres y les había arruinado la quinta noche.\n\nVolvieron a su campamento del desierto muy satisfechos.\n\nCon AKS."),
            m.quest("q_aks", "Entra en el campamento Drugo y libera a AKS."),
            m.message("Consejo", "Aksha y PsiKosnake van solos: no hay por qué luchar contra todo el campamento.\n\nPuedes hablar con los centinelas de la puerta sur o buscar el hueco del noroeste. En la posada del oasis se curan las heridas."),
            m.talk("Plan"),
        ],
    );
    m.rule(
        "puerta",
        "en_la_puerta && $libre==0 && $dentro==0",
        &[m.talk("Puerta")],
    );
    // Let through: the yard takes them for its own as well.
    let mut pass = vec![m.set("$dentro=1")];
    pass.extend(m.relate(1, 2, WANTS_PEACE));
    pass.push(m.chat(
        "Los Drugo creen que sois de los suyos. No ataquéis a nadie hasta llegar a la prisión.",
    ));
    m.rule("cuela", "$puerta==1", &pass);
    let mut alarm = vec![m.set("$dentro=1")];
    alarm.extend(m.relate(1, 3, WANTS_WAR));
    alarm.push(m.chat("¡Os han descubierto!"));
    m.rule("alarma", "$puerta==2", &alarm);
    m.rule(
        "detras",
        "por_detras && $dentro==0",
        &[
            m.set("$dentro=1"),
            m.chat("Nadie vigila este lado. La prisión está justo al este."),
        ],
    );
    m.rule(
        "prision",
        "con_aks && ($puerta==1 || sin_guardias)",
        &[m.talk("Prision")],
    );
    let mut flight = vec![m.unlock(&[aks]), m.give(&[aks], 1), m.set("$escapa=1")];
    flight.extend(m.relate(1, 2, WANTS_WAR));
    flight.extend(m.relate(1, 3, WANTS_WAR));
    flight.extend([
        m.done("q_aks"),
        m.quest("q_oasis", "Escapa con AKS, Aksha y PsiKosnake al oasis del sureste, donde esperan Rey Paco y Maxi."),
        m.reveal(78, 80, 7, 8000),
        m.chat("¡Han dado la alarma! Al oasis del sureste, rápido."),
        m.wait(12_000),
        m.spawn("4+2*$difficulty", "footman", 2, 2, 44, 41),
        m.wait(500),
        m.march_all(2, 72, 56),
        m.wait(25_000),
        m.march_all(2, 77, 74),
    ]);
    m.rule("huida", "$libre==1", &flight);
    m.rule(
        "oasis",
        "$escapa==1 && aks_a_salvo && aksha_a_salvo && psi_a_salvo",
        &[m.done("q_oasis"), m.wait(1000), m.talk("Oasis")],
    );
    m.rule(
        "fin",
        "$fin==1",
        &[
            m.wait(1000),
            m.story("Desde aquel día, cada vez que alguien confundía a AKS con Aksha, los dos contestaban a la vez.\n\nFueron los mejores años de HastaJuego. Pero los pueblos también se quedan vacíos: un día falta una mesa, otro día falta otra. Los jugadores hablaban de una tierra lejana, el IRC, donde se reunían los mejores.\n\nLos TH aguantaron hasta que en la taberna solo quedó su mesa."),
            m.next(M4),
        ],
    );
    let _ = round;
    m.woods(16);
    m.finish(aksha, &[(52, 38), (40, 14), (51, 17), (77, 76), (44, 41)])
}

// 4 -----------------------------------------------------------------------

/// The last neighbours of HastaJuego cross the mountains to the IRC.
fn fourth(assets: &GameAssets) -> Made {
    const SNOW: u8 = 1;
    const MUD: u8 = 2;
    const ICE: u8 = 3;
    let mut m = Map::new(
        assets,
        M4,
        "El largo camino",
        "HastaJuego se ha quedado vacío. Lleva a los últimos vecinos por las montañas hasta las tierras del IRC.",
        128,
        "snow",
        SNOW,
    )?;
    m.kingdom(1, "TH", 1, None, [0; 4]);
    m.kingdom(2, "Los bandidos del paso", 1, Some(1), [0; 4]);
    m.kingdom(3, "Los caminantes", 1, Some(1), [0; 4]);
    m.relation(1, 3, ALLY);
    m.relation(2, 3, PEACE);

    m.patches(ICE, 8);
    // Two frozen rivers cross the way; each has a ford or two.
    m.strip(&[(36., 0.), (42., 40.), (34., 80.), (40., 127.)], 3., WATER);
    m.strip(&[(84., 0.), (78., 36.), (88., 84.), (82., 127.)], 3., WATER);
    let way = [
        (8., 112.),
        (24., 96.),
        (38., 92.),
        (56., 84.),
        (60., 60.),
        (72., 46.),
        (84., 44.),
        (100., 40.),
        (108., 24.),
        (118., 12.),
    ];
    m.strip(&way, 2., MUD);
    m.strip(&[(27., 92.), (48., 90.)], 2.4, MUD);
    m.strip(&[(70., 46.), (94., 42.)], 2.4, MUD);
    // A longer, quieter road by the south.
    m.strip(
        &[
            (58., 80.),
            (72., 98.),
            (96., 100.),
            (104., 70.),
            (100., 42.),
        ],
        1.8,
        MUD,
    );

    let five = [
        m.hero(&hero("Rey Paco", 3), 1, 14, 108),
        m.hero(&hero("PsiKosnake", 3), 1, 16, 106),
        m.hero(&hero("Maxi", 3), 1, 17, 109),
        m.hero(&hero("AKS", 3), 1, 12, 106),
        m.hero(&hero("Aksha", 3), 1, 11, 109),
    ];
    let [paco, psi, maxi, aks, aksha] = five;
    let folk = m.group(8, "peon", 1, 1, 8, 113);

    // The first ford: bears. The clearing: bandits. The pass: Rommel's
    // stand. The southern road: Conan and his fire.
    m.group(6, "bear", 2, 1, 50, 88);
    m.group(8, "footman", 2, 1, 60, 70);
    m.group(5, "archer", 2, 1, 63, 66);
    let shelter = m.put("tavern", 3, 1, 50, 70);
    let (sx, sy) = m.at(shelter);

    let rommel = m.hero(&hero("Rommel", 3), 3, 74, 50);
    let mut pass = m.group(8, "maceman", 2, 1, 90, 40);
    pass.extend(m.group(6, "archer", 2, 1, 94, 38));
    pass.extend(m.group(6, "footman", 2, 1, 97, 44));

    let conan = m.hero(&hero("Conan", 3), 3, 74, 99);
    let camp = m.put("tavern", 3, 1, 68, 103);
    m.group(5, "bear", 2, 1, 98, 88);
    m.group(6, "footman", 2, 1, 103, 66);

    let late = m.group(8, "footman", 2, 1, 110, 26);
    let bows = m.group(6, "archer", 2, 1, 113, 24);
    let gate = m.put("outpost", 3, 1, 116, 8);
    let (gx, gy) = m.at(gate);
    m.put("house", 3, 1, 106, 7);
    m.put("house", 3, 1, 106, 13);

    m.event("vecinos", Event::Exists(units(1, c("peon") as u16, "5")));
    m.event(
        "llegan",
        Event::InArea(units(1, c("peon") as u16, "5"), around(gate, 7)),
    );
    m.near("paco_llega", &[paco], gate, 8);
    m.near("con_rommel", &five, rommel, 5);
    m.near("con_conan", &five, conan, 5);
    m.near("en_refugio", &five, shelter, 5);
    m.dead("paso_libre", &pass);
    m.mourn(&[
        (paco, "Rey Paco"),
        (psi, "PsiKosnake"),
        (maxi, "Maxi"),
        (aks, "AKS"),
        (aksha, "Aksha"),
    ]);
    m.dead("rommel_cae", &[rommel]);
    m.dead("conan_cae", &[conan]);
    let all = [paco, psi, maxi, aks, aksha, rommel, conan];
    m.inn(shelter, &all);
    m.inn(camp, &all);

    m.conversation(
        "Salida",
        vec![
            Say(paco, "¿Estamos todos?"),
            Say(maxi, "Ocho vecinos y nosotros. La taberna la he cerrado yo. He dejado la llave debajo del felpudo."),
            Say(psi, "¿Para quién?"),
            Say(maxi, "Para cuando volvamos."),
            Say(paco, "Despacio y juntos. Los de delante limpian el camino y los vecinos vienen detrás."),
        ],
    );
    m.conversation(
        "Refugio",
        vec![
            Say(aksha, "Un refugio con la lumbre encendida. Descansamos y seguimos."),
            Say(aks, "Desde aquí salen dos caminos. El del este va recto al paso. El del sur da un rodeo."),
            Say(psi, "En el paso se oye pelea. En el del sur se oye a uno cantando fatal."),
        ],
    );
    m.conversation(
        "Rommel",
        vec![
            Say(
                rommel,
                "¡Atrás! Hay veinte en el paso y llevo toda la mañana sin dejarles bajar.",
            ),
            Say(paco, "¿Tú solo?"),
            Say(rommel, "Alguien tenía que ponerse en medio. Se me da bien."),
            Say(
                aksha,
                "Buscamos a alguien que se ponga en medio. Somos los TH.",
            ),
            Say(rommel, "No me suena."),
            Say(psi, "A nadie le suena. Es parte del encanto."),
            Say(
                rommel,
                "Pues abrimos el paso juntos y luego me contáis eso del encanto.",
            ),
            Do("$rommel=1"),
        ],
    );
    m.conversation(
        "Conan",
        vec![
            Say(conan, "¡Gente! ¡Sentaos, que hay sitio! ¿Alguien se sabe la segunda estrofa?"),
            Say(aks, "Nadie se sabe la segunda estrofa."),
            Say(paco, "Vamos al IRC. ¿Conoces el camino?"),
            Say(conan, "Vengo de allí. Los de allí no son como los Drugo: son rápidos, precisos y no se ríen ni una vez en toda la partida."),
            Say(paco, "Entonces les hace falta alguien que cante."),
            Say(conan, "¿Me estáis invitando? No hace falta que lo digáis dos veces."),
            Do("$conan=1"),
        ],
    );
    m.conversation(
        "Llegada",
        vec![
            Say(paco, "Ahí está. El IRC."),
            Say(aks, "Es enorme. No conocemos a nadie."),
            Say(aksha, "Nos conocemos nosotros. Para empezar, es bastante."),
            Do("$fin=1"),
        ],
    );

    m.rule(
        "inicio",
        "1",
        &[
            m.only_scripts(),
            m.set("@settime(8)"),
            m.look(12, 108),
            m.story("La taberna de HastaJuego cerró un martes. No hubo batalla ni enemigo a quien culpar: la gente, sencillamente, se había ido.\n\nQuedaban ocho vecinos que no querían marcharse solos. Los TH tampoco pensaban dejarles.\n\nAl otro lado de las montañas empiezan las tierras del IRC."),
            m.quest("q_vecinos", "Lleva al menos a cinco de los ocho vecinos y a Rey Paco hasta el puesto del IRC, en el extremo noreste."),
            m.message("Consejo", "Los vecinos no saben luchar. Avanza primero con los héroes, limpia el camino y luego haz venir a los vecinos.\n\nHay más de una ruta, y en cada una espera alguien que podría unirse al clan."),
            m.talk("Salida"),
        ],
    );
    m.rule(
        "refugio",
        "en_refugio",
        &[
            m.talk("Refugio"),
            m.reveal(74, 50, 5, 5000),
            m.reveal(74, 99, 5, 5000),
        ],
    );
    m.rule("habla_rommel", "con_rommel", &[m.talk("Rommel")]);
    m.rule(
        "se_une_rommel",
        "$rommel==1",
        &[
            m.give(&[rommel], 1),
            m.set("#rommel=1"),
            m.chat("Rommel se une al clan."),
        ],
    );
    m.rule("habla_conan", "con_conan", &[m.talk("Conan")]);
    m.rule(
        "se_une_conan",
        "$conan==1",
        &[
            m.give(&[conan], 1),
            m.set("#conan=1"),
            m.chat("Conan se une al clan."),
        ],
    );
    m.rule("paso", "paso_libre", &[m.chat("El paso está despejado.")]);
    m.rule(
        "cae_rommel",
        "$rommel==1 && rommel_cae",
        &[m.lose("Rommel ha caído. Se puso en medio una vez más de la cuenta.")],
    );
    m.rule(
        "cae_conan",
        "$conan==1 && conan_cae",
        &[m.lose("Conan ha caído. Nadie sabrá nunca la segunda estrofa.")],
    );
    m.rule("sin_vecinos", "!vecinos", &[m.lose("Se han perdido demasiados vecinos en la montaña. Hay que volver a intentarlo, más despacio.")]);
    m.rule(
        "llegada",
        "llegan && paco_llega",
        &[m.done("q_vecinos"), m.wait(1000), m.talk("Llegada")],
    );
    m.rule(
        "fin",
        "$fin==1",
        &[
            m.wait(1000),
            m.story("Los vecinos de HastaJuego encontraron casa en el IRC. Los TH encontraron rivales.\n\nHabía clanes enormes, con estandartes, escuelas y cientos de victorias. Cuando los TH dijeron su nombre en la puerta, el escribano levantó la vista y preguntó cómo se escribía.\n\nCon te y con hache, le dijeron. Ya se acordará."),
            m.next(M5),
        ],
    );
    let _ = (late, bows, folk);
    m.woods(30);
    m.finish(paco, &[(sx, sy + 6), (74, 50), (gx - 2, gy + 6), (100, 60)])
}

// 5 -----------------------------------------------------------------------

/// A base to raise against a great clan: three watchtowers, a siege and a
/// duel for its respect.
fn fifth(assets: &GameAssets) -> Made {
    let mut m = Map::new(
        assets,
        M5,
        "Entre gigantes",
        "Los grandes clanes del IRC no saben quiénes son los TH. Toma las tres atalayas y gánate su respeto.",
        128,
        "grass",
        GRASS,
    )?;
    m.kingdom(1, "TH", 1, None, [1500, 1500, 2000, 2000]);
    m.kingdom(2, "Los Gigantes", 1, Some(3), [1500, 1500, 2000, 2000]);
    m.kingdom(3, "Los vigías", 1, Some(1), [0; 4]);
    m.kingdom(4, "El Gran Maestre", 1, Some(1), [0; 4]);
    m.relation(1, 4, NEUTRAL);
    m.relation(2, 3, ALLY);
    m.relation(2, 4, ALLY);
    m.relation(3, 4, ALLY);

    m.patches(GRASS_TWO, 14);
    m.blob(14., 60., 9., WATER);
    m.blob(112., 72., 9., WATER);
    m.blob(66., 116., 7., WATER);
    m.strip(
        &[(26., 100.), (40., 78.), (64., 64.), (86., 46.), (104., 26.)],
        2.,
        DIRT,
    );
    m.strip(&[(64., 64.), (40., 40.), (30., 24.)], 1.6, DIRT);
    m.strip(&[(64., 64.), (84., 84.), (96., 104.)], 1.6, DIRT);
    m.clearing(24., 102., 18.);
    m.clearing(104., 24., 18.);

    // The clan's home.
    let castle = m.put("castle", 1, 1, 20, 100);
    m.put("barrack", 1, 1, 34, 104);
    m.put("farm", 1, 1, 16, 114);
    m.put("storage", 1, 1, 14, 94);
    for (x, y) in [(28, 114), (34, 114), (24, 92)] {
        m.put("house", 1, 1, x, y);
    }
    m.mine("res_gold", 8, 90, 20_000);
    m.mine("res_gold", 40, 116, 20_000);
    m.mine("res_stone", 8, 104, 20_000);
    m.group(10, "peon", 1, 1, 26, 108);
    let six = [
        m.hero(&hero("Rey Paco", 4), 1, 32, 96),
        m.hero(&hero("PsiKosnake", 4), 1, 34, 98),
        m.hero(&hero("Maxi", 4), 1, 30, 94),
        m.hero(&hero("AKS", 4), 1, 33, 94),
        m.hero(&hero("Aksha", 4), 1, 35, 95),
        m.hero(&hero("Rommel", 4), 1, 36, 97),
    ];
    let [paco, psi, maxi, aks, aksha, rommel] = six;
    let conan = m.hero(&hero("Conan", 4), 1, 37, 95);
    m.group(6, "footman", 1, 1, 36, 92);
    m.group(4, "archer", 1, 1, 32, 90);

    // The giants' home.
    let keep = m.put("castle", 2, 1, 102, 18);
    m.put("barrack", 2, 1, 90, 14);
    m.put("farm", 2, 1, 112, 34);
    m.put("storage", 2, 1, 114, 14);
    for (x, y) in [(92, 28), (98, 32), (118, 26)] {
        m.put("house", 2, 1, x, y);
    }
    m.mine("res_gold", 118, 8, 20_000);
    m.mine("res_stone", 88, 6, 20_000);
    m.mine("res_gold", 62, 40, 12_000);
    m.mine("res_stone", 80, 72, 12_000);
    m.group(8, "peon", 2, 1, 106, 32);
    m.group(8, "footman", 2, 1, 96, 36);

    // The watchtowers.
    let mut towers = Vec::new();
    for (n, x, y) in [(1, 30, 22), (2, 64, 62), (3, 96, 106)] {
        let t = m.put("tower_wood2", 0, 1, x, y);
        let (tx, ty) = m.at(t);
        let mut guard = m.group(12, "footman", 3, 1, tx, ty + 5);
        guard.extend(m.group(7, "archer", 3, 1, tx + 3, ty + 4));
        guard.extend(m.group(5, "knight", 3, 1, tx - 4, ty + 3));
        // The two far ones are held by the best of them.
        if n != 2 {
            guard.extend(m.group(3, "maceman", 3, 1, tx - 1, ty + 7));
            guard.extend(m.group(2, "longbowman", 3, 1, tx + 2, ty + 6));
        }
        m.dead(&format!("guardia{n}"), &guard);
        // One of them gone after somebody far away does not count.
        m.event(
            &format!("vigila{n}"),
            retzar::script::Event::InArea(units(3, any::MILITARY, "1"), around(t, 14)),
        );
        m.event(
            &format!("toma{n}"),
            retzar::script::Event::InArea(units(1, any::MILITARY, "1"), around(t, 7)),
        );
        towers.push(t);
    }

    // The master and his best, who show themselves at the end.
    let master = m.hero(
        &Hero {
            name: "Gran Maestre",
            subtitle: "Señor de los Gigantes",
            class: "crusader",
            civ: 1,
            health: 750,
            attack: 26,
            defence: 9,
        },
        4,
        78,
        52,
    );
    let mut best = m.group(6, "knight", 4, 1, 80, 50);
    best.extend(m.group(4, "longbowman", 4, 1, 82, 47));
    m.hide(master);
    for &b in &best {
        m.hide(b);
    }
    let mut court = best.clone();
    court.push(master);

    m.dead("castillo_cae", &[castle]);
    m.dead("sin_corte", &court);
    m.near("ante_el_maestre", &six, master, 7);
    m.mourn(&[(paco, "Rey Paco")]);
    // A long battle among many: whoever falls here sits down, but Paco.
    for (id, name) in [
        (psi, "PsiKosnake"),
        (maxi, "Maxi"),
        (aks, "AKS"),
        (aksha, "Aksha"),
        (rommel, "Rommel"),
        (conan, "Conan"),
    ] {
        let fallen = format!("cae_{id}");
        m.dead(&fallen, &[id]);
        m.rule(
            &fallen,
            &fallen,
            &[m.chat(&format!(
                "{name} se retira de la batalla y os anima desde la hierba."
            ))],
        );
    }
    m.inn(castle, &[paco, psi, maxi, aks, aksha, rommel, conan]);
    for &t in &towers {
        m.inn(t, &[paco, psi, maxi, aks, aksha, rommel, conan]);
    }

    m.conversation(
        "Consejo",
        vec![
            Say(conan, "Ya os lo dije. Rápidos y precisos."),
            Say(maxi, "He mirado la clasificación. Salimos los últimos. Detrás de uno que lo dejó hace un año."),
            Say(paco, "Pues solo se puede subir. ¿Por dónde empezamos?"),
            Say(aksha, "Por las atalayas. Hay tres, y quien las tiene ve venir a todo el mundo. Dejadme a mí las torres."),
            Say(rommel, "Y a mí la infantería."),
        ],
    );
    m.conversation(
        "Maestre",
        vec![
            Say(master, "Así que vosotros sois los TH. Tres atalayas. Nadie nos quitaba una desde hacía años."),
            Say(paco, "Ha sido una partida muy buena."),
            Say(master, "Os hago una oferta. Entrad en mi clan. Tendréis nuestro estandarte, nuestras escuelas y un puesto entre los mejores."),
            Pick(
                paco,
                vec![
                    (
                        "Es un honor, pero ya tenemos clan.",
                        "#oferta=1",
                        vec![Say(master, "¿Un clan que no sale ni en la lista?")],
                    ),
                    (
                        "¿Podríamos entrar los siete juntos?",
                        "#oferta=2",
                        vec![
                            Say(master, "Solo tres. Los demás no dan el nivel."),
                            Say(paco, "Entonces no hay nada que hablar."),
                        ],
                    ),
                ],
            ),
            Say(psi, "Nosotros jugamos con los amigos. Lo de ganar ya, si eso, otro día."),
            Say(master, "Entonces dadnos hoy una última batalla. Mis mejores contra los vuestros. Quiero ver de qué estáis hechos."),
            Do("$duelo=1"),
        ],
    );
    m.conversation(
        "Respeto",
        vec![
            Say(conan, "¿Hemos ganado? ¿Nosotros?"),
            Say(maxi, "Que alguien lo apunte. Con la fecha."),
            Say(
                paco,
                "Mañana perderemos otra vez. Pero hoy cenamos contentos.",
            ),
            Do("$fin=1"),
        ],
    );

    m.rule(
        "inicio",
        "1",
        &[
            m.only_scripts(),
            m.set("@settime(9); @setnoattacktime(2,600000)"),
            m.look(32, 98),
            m.story("El IRC no se parece a HastaJuego. Aquí hay clanes con cientos de miembros que entrenan al amanecer y estudian cada batalla.\n\nA los TH los consideran un clan flojo. No les falta razón: casi siempre pierden.\n\nLo que nadie entiende es por qué, después de perder, se quedan riendo hasta las tantas."),
            m.quest("q_torres", "Toma las tres atalayas del valle: vence a su guardia y acércate a cada una."),
            m.quest("q_castillo", "Tu castillo no puede caer."),
            m.message("Consejo", "Los Gigantes tardarán unos diez minutos en atacarte en serio. Aprovéchalos para levantar tu economía y un buen ejército.\n\nLos héroes se curan junto al castillo y junto a las atalayas que vayas tomando. Quien caiga se retira de la batalla, pero Rey Paco tiene que aguantar hasta el final."),
            m.talk("Consejo"),
        ],
    );
    for (n, (&t, place)) in towers
        .iter()
        .zip(["del noroeste", "del centro", "del sureste"])
        .enumerate()
    {
        let n = n + 1;
        m.rule(
            &format!("atalaya{n}"),
            &format!("(guardia{n} || !vigila{n}) && toma{n}"),
            &[
                m.give(&[t], 1),
                m.set("$torres=$torres+1"),
                m.chat(&format!("La atalaya {place} es de los TH.")),
            ],
        );
    }
    let mut truce = vec![m.done("q_torres"), m.done("q_castillo")];
    truce.extend(m.relate(1, 2, WANTS_PEACE));
    truce.extend(m.relate(1, 3, WANTS_PEACE));
    truce.extend([
        m.set("@setai(2,0)"),
        m.appear(&court),
        m.wait(500),
        m.quest("q_maestre", "El Gran Maestre pide una tregua. Ve a hablar con él, al este de la atalaya del centro."),
        m.reveal(78, 52, 8, 20_000),
        m.look(78, 52),
        m.chat("El Gran Maestre de los Gigantes quiere hablar con vosotros."),
        m.set("$tregua=1"),
    ]);
    m.rule("tregua", "$torres==3", &truce);
    m.rule(
        "habla_maestre",
        "$tregua==1 && ante_el_maestre",
        &[m.talk("Maestre")],
    );
    let mut duel = vec![
        m.done("q_maestre"),
        m.quest(
            "q_duelo",
            "Vence al Gran Maestre y a su guardia. Rey Paco debe seguir en pie.",
        ),
        m.property(
            &[paco, psi, maxi, aks, aksha, rommel, conan],
            "$health=$maxhealth",
        ),
    ];
    duel.extend(m.relate(1, 4, WANTS_WAR));
    duel.push(m.march(&court, 72, 58));
    m.rule("duelo", "$duelo==1", &duel);
    m.rule(
        "cae_castillo",
        "castillo_cae && $tregua==0",
        &[m.lose("El castillo ha caído. Los Gigantes ni siquiera se han quedado a celebrarlo.")],
    );
    m.rule(
        "respeto",
        "$duelo==1 && sin_corte",
        &[m.done("q_duelo"), m.wait(2000), m.talk("Respeto")],
    );
    m.rule(
        "fin",
        "$fin==1",
        &[
            m.wait(1000),
            m.story("El Gran Maestre se levantó, se sacudió el polvo y les estrechó la mano uno por uno.\n\nLos TH no llegaron nunca a ser los primeros. Al día siguiente perdieron, y al otro también. Pero desde entonces, cuando decían su nombre, nadie preguntaba cómo se escribía.\n\nLlegaron amigos nuevos, como Rodaran y AmigosFor. Algunos desaparecían una temporada y siempre volvían. Y fueron pasando los años."),
            m.next(M6),
        ],
    );
    let _ = keep;
    m.woods(32);
    m.finish(paco, &[(30, 28), (64, 68), (96, 112), (78, 54), (100, 34)])
}

// 6 -----------------------------------------------------------------------

/// Years later the Oblivion covers HastaJuego; Paco looks for the others,
/// and what each remembers brings back a little of the light.
fn sixth(assets: &GameAssets) -> Made {
    const SNOW: u8 = 1;
    const MUD: u8 = 2;
    const EARTH: u8 = 4;
    let mut m = Map::new(
        assets,
        M6,
        "Años después",
        "El Olvido cubre HastaJuego. Reúne a los TH y vuelve a encender el faro.",
        128,
        "snow",
        SNOW,
    )?;
    m.kingdom(1, "TH", 1, None, [0; 4]);
    m.kingdom(2, "El Olvido", 1, Some(1), [0; 4]);
    m.kingdom(3, "Los de siempre", 1, Some(1), [0; 4]);
    m.relation(1, 3, ALLY);
    m.relation(2, 3, PEACE);

    m.patches(EARTH, 8);
    m.blob(30., 40., 7., WATER);
    m.blob(98., 98., 8., WATER);
    // The inn in the middle and the five roads.
    m.strip(&[(64., 70.), (40., 82.), (18., 100.)], 1.7, MUD);
    m.strip(&[(64., 70.), (84., 88.), (92., 112.)], 1.7, MUD);
    m.strip(&[(64., 70.), (36., 60.), (12., 56.)], 1.7, MUD);
    m.strip(&[(64., 70.), (92., 64.), (116., 70.)], 1.7, MUD);
    m.strip(&[(64., 70.), (56., 44.), (36., 18.)], 1.7, MUD);
    m.strip(&[(64., 70.), (78., 44.), (98., 20.)], 2., MUD);
    m.clearing(100., 18., 15.);
    m.clearing(64., 68., 11.);

    let inn = m.put("tavern", 1, 1, 62, 64);
    let (ix, iy) = m.at(inn);
    let paco = m.hero(&hero("Rey Paco", 5), 1, 64, 73);
    m.put("house", 0, 1, 52, 66);
    m.put("house", 0, 1, 74, 60);

    // Each friend, where life took them, and what keeps them there.
    let maxi = m.hero(&hero("Maxi", 5), 3, 18, 100);
    m.put("blacksmith", 3, 1, 10, 102);
    m.group(8, "skeleton", 2, 1, 38, 84);
    let psi = m.hero(&hero("PsiKosnake", 5), 3, 94, 114);
    m.put("house", 3, 1, 98, 116);
    m.group(8, "skeleton", 2, 1, 82, 88);
    m.group(4, "ghost", 2, 1, 86, 94);
    let aks = m.hero(&hero("AKS", 5), 3, 12, 58);
    let aksha = m.hero(&hero("Aksha", 5), 3, 14, 54);
    m.put("tower_wood", 3, 1, 8, 50);
    m.group(9, "skeleton", 2, 1, 34, 60);
    m.group(5, "ghost", 2, 1, 28, 58);
    let rommel = m.hero(&hero("Rommel", 5), 3, 116, 72);
    let conan = m.hero(&hero("Conan", 5), 3, 118, 68);
    m.put("tavern", 3, 1, 118, 60);
    m.group(9, "skeleton", 2, 1, 94, 64);
    m.group(5, "ghost", 2, 1, 100, 66);
    let rodaran = m.hero(&hero("Rodaran", 5), 3, 36, 18);
    let amigos = m.hero(&hero("AmigosFor", 5), 3, 33, 15);
    m.put("house", 3, 2, 26, 10);
    m.group(10, "skeleton", 2, 1, 54, 40);
    m.group(6, "ghost", 2, 1, 46, 30);
    let friends = [
        (maxi, "maxi", "Maxi"),
        (psi, "psi", "PsiKosnake"),
        (aks, "aks", "AKS"),
        (aksha, "aksha", "Aksha"),
        (rommel, "rommel", "Rommel"),
        (conan, "conan", "Conan"),
        (rodaran, "rodaran", "Rodaran"),
        (amigos, "amigos", "AmigosFor"),
    ];
    let everyone: Vec<u16> = std::iter::once(paco)
        .chain(friends.iter().map(|f| f.0))
        .collect();

    // The beacon under the Oblivion.
    let beacon = m.put("tower_stone", 0, 1, 100, 12);
    let (bx, by) = m.at(beacon);
    let mut shadow = m.group(20, "skeleton", 2, 1, bx - 3, by + 9);
    shadow.extend(m.group(16, "ghost", 2, 1, bx + 3, by + 8));
    let oblivion = m.hero(
        &Hero {
            name: "El Olvido",
            subtitle: "Lo que queda cuando nadie se acuerda",
            class: "troll",
            civ: 1,
            health: 3000,
            attack: 45,
            defence: 6,
        },
        2,
        bx,
        by + 6,
    );
    shadow.push(oblivion);

    m.dead("cae_paco", &[paco]);
    m.dead("cae_taberna", &[inn]);
    m.dead("sin_sombra", &shadow);
    m.near("en_el_faro", &everyone, beacon, 5);
    m.near("con_maxi", &everyone[..1], maxi, 4);
    m.near("con_psi", &everyone[..1], psi, 4);
    m.near("con_aks", &everyone[..1], aks, 4);
    m.near("con_rommel", &everyone[..1], rommel, 4);
    m.near("con_rodaran", &everyone[..1], rodaran, 4);
    m.inn(inn, &everyone);

    m.conversation(
        "Maxi",
        vec![
            Say(maxi, "No puede ser. ¿Paco? Pensaba que ya no quedaba nadie."),
            Say(paco, "El faro se ha apagado. El Olvido ha llegado a HastaJuego."),
            Say(maxi, "Antes de ir contigo, dime una cosa, para saber que eres tú. ¿De dónde salió nuestro nombre?"),
            Pick(
                paco,
                vec![
                    (
                        "De Thor, el dios del martillo.",
                        "$recuerdos=$recuerdos+1",
                        vec![Say(maxi, "Y del mejor martillo que he forjado en mi vida. Vamos.")],
                    ),
                    (
                        "De la Mesa del Fondo.",
                        "",
                        vec![Say(maxi, "¡Qué dices! Fue por mi martillo. Anda, vamos, que te hace falta que te lo cuente otra vez.")],
                    ),
                ],
            ),
            Do("$maxi=1"),
        ],
    );
    m.conversation(
        "Psi",
        vec![
            Say(
                psi,
                "Te he oído llegar hace un rato. Sigues pisando igual de fuerte.",
            ),
            Say(
                paco,
                "Y tú sigues escondido. Nos hacen falta los de siempre.",
            ),
            Say(psi, "¿Te acuerdas de lo primero que me dijiste del clan?"),
            Pick(
                paco,
                vec![
                    (
                        "Que era para jugar juntos.",
                        "$recuerdos=$recuerdos+1",
                        vec![Say(
                            psi,
                            "Y mira, para una cosa que prometes, la cumpliste.",
                        )],
                    ),
                    (
                        "Que íbamos a ganar todos los torneos.",
                        "",
                        vec![Say(psi, "Eso no lo dijo nadie nunca. Venga, vámonos.")],
                    ),
                ],
            ),
            Do("$psi=1"),
        ],
    );
    m.conversation(
        "AksAksha",
        vec![
            Say(paco, "¡Aks...!"),
            Say(aks, "¿Sí?"),
            Say(aksha, "¿Sí?"),
            Say(paco, "Cuánto lo echaba de menos."),
            Say(aksha, "¿Seguro que sabes cuál es cuál?"),
            Pick(
                paco,
                vec![
                    (
                        "AKS se dejó capturar porque preguntaron por Aksha.",
                        "$recuerdos=$recuerdos+1",
                        vec![Say(aks, "Levanté la mano. Lo volvería a hacer.")],
                    ),
                    (
                        "Aksha se dejó capturar porque preguntaron por AKS.",
                        "",
                        vec![Say(aksha, "Al revés. Como siempre. Vamos, anda.")],
                    ),
                ],
            ),
            Do("$aks=1"),
        ],
    );
    m.conversation(
        "RommelConan",
        vec![
            Say(conan, "¡Paco! ¡Ya me sé la segunda estrofa!"),
            Say(rommel, "Lleva años cantándola. Sácame de aquí."),
            Say(conan, "Una pregunta y vamos. ¿Qué hacían los TH después de perder?"),
            Pick(
                paco,
                vec![
                    (
                        "Quedarse riendo hasta las tantas.",
                        "$recuerdos=$recuerdos+1",
                        vec![Say(conan, "¡Ese es mi clan!")],
                    ),
                    (
                        "Entrenar al amanecer.",
                        "",
                        vec![Say(rommel, "Esos eran los otros. Nosotros al amanecer todavía no nos habíamos acostado.")],
                    ),
                ],
            ),
            Do("$rommel=1"),
        ],
    );
    m.conversation(
        "RodaranAmigos",
        vec![
            Say(rodaran, "Nosotros llegamos más tarde. No sé si contamos."),
            Say(paco, "Contáis desde el primer día."),
            Say(amigos, "Yo me fui una temporada."),
            Say(
                paco,
                "¿Y qué has hecho siempre después de irte una temporada?",
            ),
            Say(amigos, "Volver."),
            Say(paco, "Pues ya sabes."),
            Do("$recuerdos=$recuerdos+1;$rodaran=1"),
        ],
    );
    m.conversation(
        "Final",
        vec![
            Say(maxi, "Mirad el faro. Se ve desde todas partes."),
            Say(
                psi,
                "¿Os acordáis de cuando éramos tres y no nos conocía nadie?",
            ),
            Say(aks, "Ahora somos nueve y tampoco nos conoce nadie."),
            Say(aksha, "Nos conocemos nosotros."),
            Say(conan, "¿Canto?"),
            Say(rommel, "No."),
            Say(paco, "Canta, hombre. Que hoy estamos todos."),
            Do("$fin=1"),
        ],
    );

    m.rule(
        "inicio",
        "1",
        &[
            m.only_scripts(),
            m.set("@settime(18)"),
            m.look(64, 72),
            m.story("Han pasado muchos años. HastaJuego está cubierto de nieve y en la taberna no queda más que una mesa, la del fondo.\n\nRey Paco encontró la llave debajo del felpudo.\n\nHay un enemigo al que ningún clan ha vencido nunca: el Olvido. Ha apagado el faro y avanza despacio, sin hacer ruido. No se le gana con soldados. Se le gana acordándose."),
            m.quest("q_amigos", "Busca a los TH por el valle. Reúne al menos a seis de los ocho."),
            m.quest("q_taberna", "La taberna no puede caer: es el último sitio donde se acuerdan de vosotros."),
            m.message("Consejo", "Hay un camino para cada grupo de amigos. Ve con Rey Paco a hablar con ellos.\n\nTe harán preguntas sobre la historia del clan. Cada recuerdo acertado hará más fuertes a todos en la batalla final."),
            m.clock("reloj"),
        ],
    );
    let joins = |rule: &str, var: &str, ids: &[u16], n: u32, words: &str| {
        m.rule(
            rule,
            &format!("${var}==1"),
            &[
                m.give(ids, 1),
                m.set(&format!("$amigos=$amigos+{n}")),
                m.property(&[paco], "$health=$maxhealth"),
                m.chat(words),
            ],
        );
    };
    m.rule("habla_maxi", "con_maxi", &[m.talk("Maxi")]);
    joins("vuelve_maxi", "maxi", &[maxi], 1, "Maxi ha vuelto.");
    m.rule("habla_psi", "con_psi", &[m.talk("Psi")]);
    joins("vuelve_psi", "psi", &[psi], 1, "PsiKosnake ha vuelto.");
    m.rule("habla_aks", "con_aks", &[m.talk("AksAksha")]);
    joins(
        "vuelven_aks",
        "aks",
        &[aks, aksha],
        2,
        "AKS y Aksha han vuelto. O Aksha y AKS.",
    );
    m.rule("habla_rommel", "con_rommel", &[m.talk("RommelConan")]);
    joins(
        "vuelven_rommel",
        "rommel",
        &[rommel, conan],
        2,
        "Rommel y Conan han vuelto.",
    );
    m.rule("habla_rodaran", "con_rodaran", &[m.talk("RodaranAmigos")]);
    joins(
        "vuelven_rodaran",
        "rodaran",
        &[rodaran, amigos],
        2,
        "Rodaran y AmigosFor han vuelto.",
    );

    // The Oblivion comes to the inn now and then, a little more each time.
    m.rule(
        "marea",
        "reloj>=240000 && $final==0",
        &[
            m.keep(),
            m.set("$marea=$marea+1; @settime(22)"),
            m.chat("El Olvido avanza hacia la taberna."),
            m.spawn("3+$marea+$difficulty", "ghost", 2, 1, 76, 40),
            m.spawn("2+$marea", "skeleton", 2, 1, 76, 40),
            m.wait(500),
            m.act(retzar::script::Action::Order(
                units(2, c("ghost") as u16, "1"),
                spot(ix, iy + 6, 2),
                retzar::script::order::ADVANCE,
            )),
            m.wait(170_000),
        ],
    );
    // The keepers of the inn: a few neighbours with bows.
    m.group(8, "archer", 1, 1, ix + 2, iy + 8);
    m.group(6, "pikeman", 1, 1, ix + 6, iy + 6);
    m.put("tower_wood", 1, 1, ix + 7, iy - 6);

    m.rule(
        "reunidos",
        "$amigos>=6",
        &[
            m.done("q_amigos"),
            m.set("$final=1"),
            m.quest("q_faro", "Sube al faro del noreste con los TH, vence al Olvido y enciéndelo otra vez."),
            m.reveal(bx, by + 6, 8, 10_000),
            m.property(
                &everyone,
                "$maxhealth=$maxhealth+20*$recuerdos; $attack=$attack+2*$recuerdos; $health=$maxhealth",
            ),
            m.message("Los TH, otra vez", "Estáis casi todos. Cada recuerdo acertado os ha hecho más fuertes.\n\nPodéis ir a por los que faltan o subir ya al faro. Vosotros decidís."),
        ],
    );
    m.rule(
        "pierde_paco",
        "cae_paco",
        &[m.lose("Rey Paco ha caído. Pero los TH nunca retroceden: otra vez.")],
    );
    m.rule(
        "pierde_taberna",
        "cae_taberna",
        &[m.lose("La taberna ha desaparecido y nadie recuerda dónde estaba.")],
    );
    // From here on nobody is lost: whoever falls waits at the inn.
    for (id, var, name) in friends {
        let fallen = format!("cansado_{var}");
        let who = match var {
            "aksha" => "aks",
            "conan" => "rommel",
            "amigos" => "rodaran",
            v => v,
        };
        m.dead(&fallen, &[id]);
        m.rule(
            &fallen,
            &format!("${who}==1 && {fallen}"),
            &[m.chat(&format!(
                "{name} se retira de la batalla. Os espera en la mesa del fondo."
            ))],
        );
    }
    m.rule(
        "enciende",
        "$final==1 && sin_sombra && en_el_faro",
        &[
            m.give(&[beacon], 1),
            m.done("q_faro"),
            m.done("q_taberna"),
            m.set("@settime(6)"),
            m.wait(2500),
            m.talk("Final"),
        ],
    );
    m.rule(
        "fin",
        "$fin==1",
        &[
            m.wait(1000),
            m.story("Los TH nunca buscaron ser los mejores ni los más conocidos.\n\nSu legado no está en ninguna clasificación. Está en las noches que pasaron juntos, en las risas y en un juego que los unió para siempre.\n\nLa taberna de HastaJuego sigue abierta. La llave está debajo del felpudo.\n\nPara los TH, y para todos los que siguen jugando al Tzar."),
            m.win("Los TH siguen en pie."),
        ],
    );
    m.woods(30);
    m.finish(
        paco,
        &[
            (18, 98),
            (93, 110),
            (13, 56),
            (115, 70),
            (36, 20),
            (bx, by + 6),
            (76, 40),
        ],
    )
}
