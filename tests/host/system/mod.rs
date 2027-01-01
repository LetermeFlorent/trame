mod batteries;
mod broken;
mod cards;
mod disks;
mod machine;
mod order;
mod readings;
mod sockets;
mod tree;

use trame::host::system::Wording;

const WORDS: Wording = Wording {
    decimal: ',',
    units: ["o", "Ko", "Mo", "Go", "To"],
    day: "j",
    resting: "en veille",
};
