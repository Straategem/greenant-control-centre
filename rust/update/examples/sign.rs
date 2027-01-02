//! For whoever publishes GreenAnt. `sign new` prints a new private key then its public half. `sign list FILE` reads the private key from standard input and prints the signed list.
use greenant_update::list::{Envelope, PURPOSE, hex, read, to_hex};
use aws_lc_rs::{rand::SystemRandom, signature::{Ed25519KeyPair, KeyPair}};
fn main() {
    let a: Vec<_> = std::env::args().skip(1).collect();
    match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["new"] => { let k = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).expect("random numbers"); println!("{}\n{}", to_hex(k.as_ref()), to_hex(Ed25519KeyPair::from_pkcs8(k.as_ref()).expect("a fresh key").public_key().as_ref())); }
        ["list", file] => {
            let mut k = String::new(); std::io::stdin().read_line(&mut k).expect("a key"); let k = Ed25519KeyPair::from_pkcs8(&hex(k.trim()).expect("a key in hex")).expect("a valid key"); let signed = std::fs::read_to_string(file).expect("the list");
            let text = serde_json::to_string(&Envelope { signature: to_hex(k.sign(&[PURPOSE, signed.as_bytes()].concat()).as_ref()), signed }).expect("JSON"); read(&text, &[k.public_key().as_ref().try_into().expect("32 bytes")]).expect("a list GreenAnt accepts"); println!("{text}");
        }
        _ => { eprintln!("sign new | sign list FILE"); std::process::exit(2); }
    }
}
