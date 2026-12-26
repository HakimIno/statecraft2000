//! In-process byte queues standing in for a connection. Frames keep their
//! boundaries and order. Tests may drop or hold frames to simulate loss.
use std::collections::VecDeque;

#[derive(Default)]
pub struct Link {
    to_host: VecDeque<Vec<u8>>,
    to_client: VecDeque<Vec<u8>>,
    bytes_to_client: usize,
    largest_to_client: usize,
}

impl Link {
    pub fn send_to_host(&mut self, frame: Vec<u8>) {
        self.to_host.push_back(frame);
    }

    pub fn send_to_client(&mut self, frame: Vec<u8>) {
        self.bytes_to_client += frame.len();
        self.largest_to_client = self.largest_to_client.max(frame.len());
        self.to_client.push_back(frame);
    }

    pub fn host_inbox(&mut self) -> impl Iterator<Item = Vec<u8>> + '_ {
        self.to_host.drain(..)
    }

    pub fn client_inbox(&mut self) -> impl Iterator<Item = Vec<u8>> + '_ {
        self.to_client.drain(..)
    }

    pub fn bytes_to_client(&self) -> usize {
        self.bytes_to_client
    }

    pub fn largest_to_client(&self) -> usize {
        self.largest_to_client
    }
}
