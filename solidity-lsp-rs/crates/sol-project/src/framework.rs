#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Framework {
    Foundry,
    HardhatTwo,
    HardhatThree,
    Ape,
    Brownie,
    Truffle,
    Plain,
}

impl Framework {
    pub fn title(self) -> &'static str {
        match self {
            Framework::Foundry => "Foundry",
            Framework::HardhatTwo => "Hardhat 2",
            Framework::HardhatThree => "Hardhat 3",
            Framework::Ape => "ApeWorX",
            Framework::Brownie => "Brownie",
            Framework::Truffle => "Truffle",
            Framework::Plain => "Plain",
        }
    }
}
