# Solidity – Fast IntelliSense, Compiler & Deploy

Solidity support that works in every kind of project: Foundry, Hardhat 2 and 3, ApeWorX, Brownie, Truffle and plain `.sol` files.
The project root is found for each file, also when the Solidity project lives in a sub folder of a bigger repository.

## Features

- **Imports that work.** Remappings, `node_modules`, `lib`, Ape and Brownie packages, `npm/` and `project/` prefixes of Hardhat 3.
- **Language features.** Completion (members, `using for`, auto import), go to definition, type definition, implementations, references, rename, hover (selector, NatSpec), signature help, inlay hints, code lens, outline, workspace symbols, semantic colors.
- **Compiler errors while you type.** The right `solc` is chosen from the project config and `pragma`, downloaded once and reused.
- **Quick fixes.** Import a missing name, add SPDX or pragma, `override`, `view`/`pure`, data location, implement missing functions, generate NatSpec, remove unused imports.
- **Formatter.** `forge fmt`, Prettier (with the Solidity plugin) or a built-in re-indenter.
- **Deploy & Run.** Start anvil or use any RPC URL. Deploy, call, read events and revert reasons.
- **Debugger.** Replay a transaction and step through the Solidity source.
- **Tests.** Foundry tests in the Testing view.
- **Tools.** Static analysis, gas lens, flatten, inheritance graph, Sourcify verification, copy ABI.

## Commands

Open the command palette and type `Solidity:`. Use **Solidity: Show Project Info** to see which project, folders and remappings were found for the open file.

## Settings

| Setting | Meaning |
|---|---|
| `solidity.roots` | Project roots, only when the automatic search is wrong |
| `solidity.remappings` | Extra remappings |
| `solidity.solc.version` / `solidity.solc.path` | Fixed compiler |
| `solidity.compile.onType` | Compile while typing |
| `solidity.formatter` | `auto`, `forge`, `prettier`, `builtin`, `none` |
| `solidity.deploy.rpcUrl` | RPC URL for Deploy & Run |

## Requirements

- Internet access for the first download of a `solc` version. Versions found in `~/.svm`, `~/.solcx` and the Hardhat cache are reused.
- `anvil` (Foundry) for the local VM in Deploy & Run, `forge` for the Foundry test explorer.
