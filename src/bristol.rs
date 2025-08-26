#![allow(clippy::all)]
//! This module implements a reader for "Bristol Fashion" circuit definition files.
//! From https://github.com/GaloisInc/swanky/blob/dev/edge/bristol-fashion/src/lib.rs

use std::io::BufRead;
use std::str::SplitWhitespace;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("I/O Error: `{0}`")]
    IOError(#[from] std::io::Error),
    #[error("Parse Error (Int): `{0}`")]
    ParseIntError(#[from] std::num::ParseIntError),
    #[error("Parse Error (Bristol): `{0}`")]
    ParseBristolError(String),
}

pub type Wire = u64;

#[derive(Debug, Copy, Clone)]
pub enum Gate {
    XOR { a: Wire, b: Wire, out: Wire },
    AND { a: Wire, b: Wire, out: Wire },
    INV { a: Wire, out: Wire },
}

/// A Bristol Fashion circuit.
#[derive(Default, Debug, Clone)]
pub struct Circuit {
    /// The number of gates in this circuit.    
    ngates: u64,
    /// The number of wires in this circuit.    
    nwires: u64,
    /// The sizes of each input to this circuit.
    /// For example, `vec![64, 64]` denotes a circuit with
    /// two inputs of `64` bits each.    
    input_sizes: Vec<u64>,
    /// The sizes of each output of this circuit.
    /// For example, `vec![64]` denotes a circuit with
    /// one output of `64` bits.    
    output_sizes: Vec<u64>,
    /// A topologically sorted list of gates.
    gates: Vec<Gate>,
}

type Input = Vec<bool>;
type Output = Vec<bool>;

impl Circuit {
    pub fn eval(&self, inputs: Vec<Input>) -> Vec<Output> {
        assert_eq!(inputs.len(), self.input_sizes.len());
        inputs
            .iter()
            .zip(self.input_sizes.iter())
            .for_each(|(input, input_size)| assert_eq!(input.len(), *input_size as usize));

        let mut wires = vec![false; self.nwires as usize];

        for (idx, input) in inputs.iter().flatten().enumerate() {
            wires[idx] = *input;
        }

        for op in &self.gates {
            match *op {
                Gate::XOR { a, b, out } => {
                    wires[out as usize] = wires[a as usize] ^ wires[b as usize]
                }
                Gate::AND { a, b, out } => {
                    wires[out as usize] = wires[a as usize] & wires[b as usize]
                }
                Gate::INV { a, out } => wires[out as usize] = !wires[a as usize],
            };
        }

        let outputs_size = self.output_sizes().into_iter().sum::<u64>() as usize;
        let outputs_values = &wires[(wires.len() - outputs_size)..];
        let mut output_idx = 0;
        let mut outputs = vec![];
        for output_size in self.output_sizes.iter() {
            let output_size = *output_size as usize;
            let output = outputs_values[output_idx..(output_idx + output_size)].to_vec();
            outputs.push(output);
            output_idx += output_size;
        }

        outputs
    }

    pub fn ngates(&self) -> u64 {
        self.ngates
    }

    pub fn nwires(&self) -> u64 {
        self.nwires
    }

    pub fn into_input_sizes(self) -> Vec<u64> {
        self.input_sizes
    }

    pub fn input_sizes(&self) -> &Vec<u64> {
        &self.input_sizes
    }

    pub fn input_sizes_mut(&mut self) -> &mut Vec<u64> {
        &mut self.input_sizes
    }

    pub fn into_output_sizes(self) -> Vec<u64> {
        self.output_sizes
    }

    pub fn output_sizes(&self) -> &Vec<u64> {
        &self.output_sizes
    }

    pub fn output_sizes_mut(&mut self) -> &mut Vec<u64> {
        &mut self.output_sizes
    }

    pub fn into_gates(self) -> Vec<Gate> {
        self.gates
    }

    pub fn gates(&self) -> &Vec<Gate> {
        &self.gates
    }

    pub fn gates_mut(&mut self) -> &mut Vec<Gate> {
        &mut self.gates
    }

    fn count_gates<F>(&self, f: F) -> u64
    where
        F: FnMut(&Gate) -> bool,
    {
        self.gates
            .iter()
            .copied()
            .filter(f)
            .count()
            .try_into()
            .unwrap()
    }

    /// The number of XOR gates in this circuit.
    pub fn nxor(&self) -> u64 {
        self.count_gates(|g| matches!(g, Gate::XOR { .. }))
    }

    /// The number of AND gates in this circuit.
    pub fn nand(&self) -> u64 {
        self.count_gates(|g| matches!(g, Gate::AND { .. }))
    }

    /// The number of INV gates in this circuit.
    pub fn ninv(&self) -> u64 {
        self.count_gates(|g| matches!(g, Gate::INV { .. }))
    }
}

struct Reader<R: BufRead> {
    reader: R,
    line: String,
    row: usize,
}

impl<R: BufRead> Reader<R> {
    fn new(reader: R) -> Self {
        let line = String::new();
        let row = 0;
        Self { reader, line, row }
    }

    fn next_line(&mut self) -> Result<Option<SplitWhitespace<'_>>, Error> {
        self.line.clear();
        let n = self.reader.read_line(&mut self.line)?;
        self.row += 1;
        Ok(if n != 0 {
            Some(self.line.split_whitespace())
        } else {
            None
        })
    }

    fn expect_line(&mut self) -> Result<SplitWhitespace<'_>, Error> {
        let row = self.row;
        let ret = self.next_line()?;
        ret.ok_or_else(|| Error::ParseBristolError(format!("unexpected EOF on line {}", row)))
    }

    fn read_u64(tokens: &mut SplitWhitespace, msg: &str) -> Result<u64, Error> {
        tokens
            .next()
            .ok_or_else(|| Error::ParseBristolError(msg.to_string()))?
            .parse::<u64>()
            .map_err(Error::from)
    }

    fn read_bool(tokens: &mut SplitWhitespace, msg: &str) -> Result<bool, Error> {
        let x = tokens
            .next()
            .ok_or_else(|| Error::ParseBristolError(msg.to_string()))?
            .parse::<u8>()?;
        Self::parsing_assert(x == 0 || x == 1, format!("expected 0 or 1, but got {}", x))?;
        Ok(if x == 0 { false } else { true })
    }

    fn read_gate_kind<'a>(tokens: &mut SplitWhitespace<'a>) -> Result<&'a str, Error> {
        tokens.next_back().ok_or_else(|| {
            Error::ParseBristolError("unexpected EOL, expected gate kind".to_string())
        })
    }

    fn read_ngates(tokens: &mut SplitWhitespace) -> Result<u64, Error> {
        Self::read_u64(tokens, "unexpected EOL, expected ngates")
    }

    fn read_nwires(tokens: &mut SplitWhitespace) -> Result<u64, Error> {
        Self::read_u64(tokens, "unexpected EOL, expected nwires")
    }

    fn read_ninputs(tokens: &mut SplitWhitespace) -> Result<u64, Error> {
        Self::read_u64(tokens, "unexpected EOL, expected ninputs")
    }

    fn read_input_size(tokens: &mut SplitWhitespace) -> Result<u64, Error> {
        Self::read_u64(tokens, "unexpected EOL, expected input size")
    }

    fn read_noutputs(tokens: &mut SplitWhitespace) -> Result<u64, Error> {
        Self::read_u64(tokens, "unexpected EOL, expected noutputs")
    }

    fn read_output_size(tokens: &mut SplitWhitespace) -> Result<u64, Error> {
        Self::read_u64(tokens, "unexpected EOL, expected output size")
    }

    fn read_gate_input_arity(tokens: &mut SplitWhitespace) -> Result<u64, Error> {
        Self::read_u64(tokens, "unexpected EOL, expected gate input arity")
    }

    fn read_gate_output_arity(tokens: &mut SplitWhitespace) -> Result<u64, Error> {
        Self::read_u64(tokens, "unexpected EOL, expected gate output arity")
    }

    fn read_gate_input(tokens: &mut SplitWhitespace) -> Result<u64, Error> {
        Self::read_u64(tokens, "unexpected EOL, expected gate input")
    }

    fn read_gate_input_lit(tokens: &mut SplitWhitespace) -> Result<bool, Error> {
        Self::read_bool(tokens, "unexpected EOL, expected gate input lit")
    }

    fn read_gate_output(tokens: &mut SplitWhitespace) -> Result<u64, Error> {
        Self::read_u64(tokens, "unexpected EOL, expected gate output")
    }

    fn parsing_assert(cond: bool, msg: String) -> Result<(), Error> {
        if cond {
            Ok(())
        } else {
            Err(Error::ParseBristolError(msg))
        }
    }

    fn read_binary_gate(tokens: &mut SplitWhitespace) -> Result<(Wire, Wire, Wire), Error> {
        let in_arity = Self::read_gate_input_arity(tokens)?;
        Self::parsing_assert(
            in_arity == 2,
            format!("unexpected input arity, expected 2 but got {}", in_arity),
        )?;
        let out_arity = Self::read_gate_output_arity(tokens)?;
        Self::parsing_assert(
            out_arity == 1,
            format!("unexpected output arity, expected 1 but got {}", out_arity),
        )?;
        let a = Self::read_gate_input(tokens)?;
        let b = Self::read_gate_input(tokens)?;
        let out = Self::read_gate_output(tokens)?;
        let _ = Self::read_eol(tokens)?;
        Ok((a, b, out))
    }

    fn read_unary_gate(tokens: &mut SplitWhitespace) -> Result<(Wire, Wire), Error> {
        let in_arity = Self::read_gate_input_arity(tokens)?;
        Self::parsing_assert(
            in_arity == 1,
            format!("unexpected input arity, expected 1 but got {}", in_arity),
        )?;
        let out_arity = Self::read_gate_output_arity(tokens)?;
        Self::parsing_assert(
            out_arity == 1,
            format!("unexpected output arity, expected 1 but got {}", out_arity),
        )?;
        let a = Self::read_gate_input(tokens)?;
        let out = Self::read_gate_output(tokens)?;
        let _ = Self::read_eol(tokens)?;
        Ok((a, out))
    }

    fn read_eq_gate(tokens: &mut SplitWhitespace) -> Result<(bool, Wire), Error> {
        let in_arity = Self::read_gate_input_arity(tokens)?;
        Self::parsing_assert(
            in_arity == 1,
            format!("unexpected input arity, expected 1 but got {}", in_arity),
        )?;
        let out_arity = Self::read_gate_output_arity(tokens)?;
        Self::parsing_assert(
            out_arity == 1,
            format!("unexpected output arity, expected 1 but got {}", out_arity),
        )?;
        let lit = Self::read_gate_input_lit(tokens)?;
        let out = Self::read_gate_output(tokens)?;
        let _ = Self::read_eol(tokens)?;
        Ok((lit, out))
    }

    fn read_eol(tokens: &mut SplitWhitespace) -> Result<(), Error> {
        let x = tokens.next();
        match x {
            Some(_) => Err(Error::ParseBristolError(
                "unexpected token, expected EOL".to_string(),
            )),
            None => Ok(()),
        }
    }

    fn read(mut self) -> Result<Circuit, Error> {
        // Read number of gates (`ngates`) and number of wires (`nwires`) from first line
        let mut tokens = self.expect_line()?;
        let ngates = Self::read_ngates(&mut tokens)?;
        let nwires = Self::read_nwires(&mut tokens)?;
        let _ = Self::read_eol(&mut tokens)?;

        // Read number of inputs and sizes from second line
        let mut tokens = self.expect_line()?;
        let ninputs = Self::read_ninputs(&mut tokens)?;
        let mut input_sizes = Vec::with_capacity(usize::try_from(ninputs).unwrap());
        for _ in 0..ninputs {
            let input_size = Self::read_input_size(&mut tokens)?;
            input_sizes.push(input_size);
        }
        let _ = Self::read_eol(&mut tokens)?;

        // Read number of outputs and sizes from third line
        let mut tokens = self.expect_line()?;
        let noutputs = Self::read_noutputs(&mut tokens)?;
        let mut output_sizes = Vec::with_capacity(usize::try_from(noutputs).unwrap());
        for _ in 0..noutputs {
            let output_size = Self::read_output_size(&mut tokens)?;
            output_sizes.push(output_size);
        }
        let _ = Self::read_eol(&mut tokens)?;

        // Skip an empty line
        let mut tokens = self.expect_line()?;
        let _ = Self::read_eol(&mut tokens)?;

        // Read gates from remaining lines
        let mut gates: Vec<Gate> = Vec::with_capacity(usize::try_from(ngates).unwrap());
        for i in 0..ngates {
            let mut tokens = self.expect_line()?;
            let gate_kind = Self::read_gate_kind(&mut tokens)?;
            match gate_kind {
                "XOR" => {
                    let (a, b, out) = Self::read_binary_gate(&mut tokens)?;
                    gates.push(Gate::XOR { a, b, out });
                }
                "AND" => {
                    let (a, b, out) = Self::read_binary_gate(&mut tokens)?;
                    gates.push(Gate::AND { a, b, out });
                }
                "INV" => {
                    let (a, out) = Self::read_unary_gate(&mut tokens)?;
                    gates.push(Gate::INV { a, out });
                }
                "MAND" => {
                    let error_msg = format!(
                        "unexpected gate kind on line {}: MAND only supported by extended format",
                        5 + i
                    );
                    return Err(Error::ParseBristolError(error_msg));
                }
                _ => {
                    let error_msg =
                        format!("unexpected gate kind on line {}: {}", 5 + i, gate_kind);
                    return Err(Error::ParseBristolError(error_msg));
                }
            }
        }

        // Skip trailing empty lines, but make sure they are empty
        loop {
            let tokens = self.next_line()?;
            match tokens {
                None => {
                    break;
                }
                Some(mut tokens) => {
                    let _ = Self::read_eol(&mut tokens)?;
                }
            }
        }

        Ok(Circuit {
            ngates,
            nwires,
            input_sizes,
            output_sizes,
            gates,
        })
    }
}

/// Parses a reader formatted as Bristol Fashion into a `Circuit`.
/// Produces an I/O error on failure to read, and a parse error if
/// the reader is not well-formed Bristol Fashion.
pub fn read<R: BufRead>(reader: R) -> Result<Circuit, Error> {
    Reader::new(reader).read()
}
