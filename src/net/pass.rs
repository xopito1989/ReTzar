//! What the lobby and the relays share without trusting anyone else: the
//! passes that open a relay's games, and the proofs of who is who on the
//! link between them. All of it rests on one secret, which both read from
//! their environment and no player ever sees.
use super::state::{base64, unbase64};
use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A pass opens the game only for so long; the game itself has no limit.
pub const PASS_LIFE: Duration = Duration::from_secs(90);
/// The shortest secret the servers accept.
pub const LEAST_SECRET: usize = 32;

/// Random text for names nobody may guess: `n` bytes in base64.
pub fn random(n: usize) -> String {
    let mut bytes = vec![0; n];
    getrandom::fill(&mut bytes).expect("numeri casuali del sistema");
    base64(&bytes)
}

fn seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The keys drawn from the shared secret, one for each use.
#[derive(Clone)]
pub struct Keys {
    pass: [u8; 32],
    link: [u8; 32],
}
/// Who may enter which game of a relay.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pass {
    pub session: String,
    pub id: u32,
    /// Seconds since 1970.
    pub until: u64,
    /// Each pass is used once.
    pub nonce: String,
}
impl Keys {
    pub fn new(secret: &str) -> crate::Result<Self> {
        if secret.trim().len() < LEAST_SECRET {
            return Err(crate::invalid(
                "RETZAR_SECRET must have at least 32 characters",
            ));
        }
        let secret = secret.trim().as_bytes();
        Ok(Self {
            pass: blake3::derive_key("ReTzar 2026-12 relay passes", secret),
            link: blake3::derive_key("ReTzar 2026-12 lobby-relay link", secret),
        })
    }
    pub fn issue(&self, session: &str, id: u32) -> String {
        self.seal(&Pass {
            session: session.into(),
            id,
            until: seconds() + PASS_LIFE.as_secs(),
            nonce: random(12),
        })
    }
    fn seal(&self, pass: &Pass) -> String {
        let body = serde_json::to_vec(pass).unwrap_or_default();
        let mac = blake3::keyed_hash(&self.pass, &body);
        format!("{}.{}", base64(&body), base64(mac.as_bytes()))
    }
    /// The pass, if this server's secret made it and it still holds.
    pub fn open(&self, text: &str) -> Option<Pass> {
        let (body, mac) = text.split_once('.')?;
        let body = unbase64(body)?;
        let mac: [u8; 32] = unbase64(mac)?.try_into().ok()?;
        // blake3 compares hashes in constant time.
        if blake3::keyed_hash(&self.pass, &body) != blake3::Hash::from(mac) {
            return None;
        }
        let pass: Pass = serde_json::from_slice(&body).ok()?;
        (pass.until >= seconds()).then_some(pass)
    }
    /// The answer of `who` («lobby» or «relay») to the other's `question`.
    pub fn prove(&self, who: &str, question: &str) -> String {
        let mac = blake3::keyed_hash(&self.link, format!("{who}\n{question}").as_bytes());
        base64(mac.as_bytes())
    }
    pub fn proves(&self, who: &str, question: &str, answer: &str) -> bool {
        let right = blake3::keyed_hash(&self.link, format!("{who}\n{question}").as_bytes());
        unbase64(answer)
            .and_then(|a| <[u8; 32]>::try_from(a).ok())
            .is_some_and(|a| right == blake3::Hash::from(a))
    }
}

/// What the lobby tells a relay.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum ToRelay {
    /// Prove who you are.
    Question {
        nonce: String,
    },
    /// The lobby's proof for the relay's question.
    Known {
        proof: String,
    },
    /// A game starts: only these players, the host first.
    Open {
        session: String,
        game: serde_json::Value,
        players: Vec<super::Member>,
        /// It counts for the ranking.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        contest: Option<super::ranking::Contest>,
    },
    /// The result of this game is kept.
    Noted {
        session: String,
    },
    Ping,
}
/// What a relay tells the lobby.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum FromRelay {
    Hello {
        proof: String,
        nonce: String,
        /// Where the players reach it.
        address: String,
        capacity: usize,
        /// The games it is playing.
        sessions: Vec<String>,
    },
    Opened {
        session: String,
    },
    Refused {
        session: String,
    },
    Ended {
        session: String,
    },
    /// How a game that counts for the ranking ended; told again until it is
    /// [`ToRelay::Noted`].
    Result(super::ranking::Outcome),
    Ping,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn keys(c: &str) -> Keys {
        Keys::new(&c.repeat(32)).unwrap()
    }
    #[test]
    fn a_pass_holds_only_as_it_was_made() {
        let k = keys("a");
        let text = k.issue("s1", 7);
        let pass = k.open(&text).unwrap();
        assert_eq!((pass.session.as_str(), pass.id), ("s1", 7));
        assert_eq!(keys("b").open(&text), None);
        let (body, mac) = text.split_once('.').unwrap();
        let forged = serde_json::to_vec(&Pass {
            id: 8,
            ..pass.clone()
        })
        .unwrap();
        assert_eq!(k.open(&format!("{}.{mac}", base64(&forged))), None);
        assert_eq!(k.open(body), None);
        assert_eq!(k.open(""), None);
        let old = k.seal(&Pass {
            until: seconds() - 1,
            ..pass
        });
        assert_eq!(k.open(&old), None);
        assert_ne!(k.issue("s1", 7), text);
    }
    #[test]
    fn a_proof_is_of_one_side_and_one_question() {
        let k = keys("a");
        let proof = k.prove("relay", "x");
        assert!(k.proves("relay", "x", &proof));
        assert!(!k.proves("lobby", "x", &proof));
        assert!(!k.proves("relay", "y", &proof));
        assert!(!keys("b").proves("relay", "x", &proof));
        assert!(Keys::new("corta").is_err());
    }
}
