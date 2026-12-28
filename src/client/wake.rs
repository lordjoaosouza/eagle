use crate::proto::NetworkCard;
use std::io;
use std::net::{Ipv4Addr, UdpSocket};

const DISCARD_PORT: u16 = 9;
const REPEATS: usize = 3;

pub fn wake(cards: &[NetworkCard]) -> io::Result<()> {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    s.set_broadcast(true)?;
    for card in cards {
        let packet = magic_packet(card.mac);
        for _ in 0..REPEATS {
            s.send_to(&packet, (Ipv4Addr::from(card.broadcast), DISCARD_PORT))?;
        }
    }
    Ok(())
}

fn magic_packet(mac: [u8; 6]) -> Vec<u8> {
    let mut packet = vec![0xff; 6];
    packet.extend(mac.repeat(16));
    packet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_packet_network_cards_wait_for() {
        let packet = magic_packet([1, 2, 3, 4, 5, 6]);
        assert_eq!(packet.len(), 102);
        assert_eq!(packet[..6], [0xff; 6]);
        assert!(packet[6..].chunks(6).all(|mac| mac == [1, 2, 3, 4, 5, 6]));
    }
}
