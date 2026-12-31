mod broken;
mod order;
mod readings;
mod tree;

use trame::host::system::Wording;

const WORDS: Wording = Wording {
    decimal: ',',
    units: ["o", "Ko", "Mo", "Go", "To"],
    day: "j",
};
