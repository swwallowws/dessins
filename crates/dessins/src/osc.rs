use crate::adjustable_variable::types::Context;
use nannou::prelude::*;
use nannou_osc::{receiver, rosc::OscPacket, Bundle, Message, Packet, Receiver};
use std::{
    collections::{HashMap, VecDeque},
    net::SocketAddr,
};

const PORT: u16 = 34254;
const MAX_PACKETS: usize = 10;

#[derive(Default)]
pub struct Osc {
    receiver: Option<Receiver>,
    received_packets: VecDeque<(SocketAddr, Packet)>,
    connect_error: Option<String>,
}

impl Osc {
    pub fn update(&mut self, ui: &mut egui::Ui) -> Context {
        let mut disconnect = false;

        match &self.receiver {
            Some(receiver) => {
                if ui.button("disconnect").clicked() {
                    disconnect = true;
                }

                for (packet, addr) in receiver.try_iter() {
                    self.received_packets.push_back((addr, packet));
                }

                while self.received_packets.len() > MAX_PACKETS {
                    self.received_packets.pop_front();
                }
            }
            None => {
                if ui.button(format!("connect (port {})", PORT)).clicked() {
                    match receiver(PORT) {
                        Ok(receiver) => {
                            self.receiver = Some(receiver);
                            self.connect_error = None;
                        }
                        Err(error) => {
                            self.connect_error = Some(format!("couldn't listen: {error}"));
                        }
                    }
                }
                if let Some(error) = &self.connect_error {
                    ui.label(error);
                }
            }
        }

        if disconnect {
            self.receiver = None;
            // nothing is listening any more: no old value should still drive a drawing
            self.received_packets.clear();
        }

        let packets = self.received_packets.iter().map(|(_addr, packet)| packet);
        let mut context = Context::new(Default::default());
        *context = merge_packets(packets);
        context
    }
}

/// The values the packets carry, oldest first, so a later packet's value for a key wins.
fn merge_packets<'a>(packets: impl Iterator<Item = &'a Packet>) -> HashMap<String, f32> {
    let mut merged = HashMap::new();
    for packet in packets {
        merged.extend(process_packet(packet));
    }
    merged
}

fn process_packet(packet: &Packet) -> HashMap<String, f32> {
    let mut map = HashMap::new();
    if let Packet::Bundle(Bundle {
        timetag: _timetag,
        content,
    }) = packet
    {
        if let Some(OscPacket::Message(Message { addr: _addr, args })) = content.first() {
            let mut prefix = "";

            for pair in args.chunks(2) {
                if let (Some(nannou_osc::Type::String(key)), Some(value)) =
                    (pair.first(), pair.get(1))
                {
                    match value {
                        nannou_osc::Type::Double(d) => {
                            map.insert(key.clone(), *d as f32);
                        }
                        nannou_osc::Type::Float(f) => {
                            map.insert(key.clone(), *f);
                        }
                        nannou_osc::Type::String(s) => {
                            if key == "s" {
                                prefix = s;
                            }
                        }
                        _ => continue,
                    };
                }
            }

            let map = map
                .into_iter()
                .map(|(k, v)| (format!("{}{}", prefix, k), v))
                .collect();

            return map;
        }
    }

    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use nannou_osc::{rosc::OscTime, Type};

    fn bundle(args: Vec<Type>) -> Packet {
        Packet::Bundle(Bundle {
            timetag: OscTime {
                seconds: 0,
                fractional: 0,
            },
            content: vec![OscPacket::Message(Message {
                addr: "/dirt/play".to_string(),
                args,
            })],
        })
    }

    fn float(key: &str, value: f32) -> [Type; 2] {
        [Type::String(key.to_string()), Type::Float(value)]
    }

    #[test]
    fn the_newest_packet_wins() {
        let packets = [
            bundle(float("gain", 0.1).to_vec()),
            bundle(float("gain", 0.2).to_vec()),
            bundle(float("gain", 0.3).to_vec()),
        ];
        let merged = merge_packets(packets.iter());
        assert_eq!(merged.get("gain"), Some(&0.3));
    }

    #[test]
    fn keys_only_in_older_packets_are_kept() {
        let packets = [
            bundle(float("speed", 2.0).to_vec()),
            bundle(float("gain", 0.5).to_vec()),
        ];
        let merged = merge_packets(packets.iter());
        assert_eq!(merged.get("speed"), Some(&2.0));
        assert_eq!(merged.get("gain"), Some(&0.5));
    }

    #[test]
    fn a_sound_name_prefixes_its_keys() {
        let mut args = vec![Type::String("s".to_string()), Type::String("bd".to_string())];
        args.extend(float("gain", 0.7));
        let merged = merge_packets([bundle(args)].iter());
        assert_eq!(merged.get("bdgain"), Some(&0.7));
    }
}
