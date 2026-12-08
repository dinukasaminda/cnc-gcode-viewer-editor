use super::*;

pub(super) fn parse(bytes: &[u8], units: LengthUnit, limits: ImportLimits) -> Result<Mesh> {
    // Binary STL may begin with "solid". An exact count/length match takes precedence.
    if bytes.len() >= 84 {
        let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
        if count.checked_mul(50).and_then(|n| n.checked_add(84)) == Some(bytes.len()) {
            if count > limits.max_triangles {
                return Err(Error::Limit("triangles"));
            }
            let mut builder = Builder::new(units, limits);
            builder.object("model")?;
            for record in bytes[84..].chunks_exact(50) {
                let mut triangle = [0; 3];
                for (i, vertex) in triangle.iter_mut().enumerate() {
                    let point = std::array::from_fn(|axis| {
                        let start = 12 + i * 12 + axis * 4;
                        f32::from_le_bytes(record[start..start + 4].try_into().unwrap()) as f64
                    });
                    *vertex = builder.vertex(point)?;
                }
                builder.triangle(triangle)?;
            }
            return Ok(builder.mesh);
        }
    }
    parse_ascii(bytes, units, limits)
}

fn expect(tokens: &mut std::str::SplitWhitespace<'_>, value: &str) -> Result<()> {
    if tokens.next() != Some(value) {
        return Err(Error::Parse(format!("expected STL token '{value}'")));
    }
    Ok(())
}

fn parse_ascii(bytes: &[u8], units: LengthUnit, limits: ImportLimits) -> Result<Mesh> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| Error::Parse("truncated binary or non-UTF-8 ASCII STL".into()))?;
    let mut builder = Builder::new(units, limits);
    let mut in_solid = false;
    let mut facet_text = String::new();
    let mut in_facet = false;
    for (line_number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut tokens = line.split_whitespace();
        let kind = tokens.next().unwrap();
        match kind {
            "solid" if !in_solid && !in_facet => {
                builder.object(line[5..].trim())?;
                in_solid = true;
            }
            "endsolid" if in_solid && !in_facet => {
                in_solid = false;
            }
            "facet" if in_solid && !in_facet => {
                facet_text.clear();
                facet_text.push_str(line);
                facet_text.push(' ');
                in_facet = true;
            }
            "outer" | "vertex" | "endloop" | "endfacet" if in_facet => {
                // A facet has a bounded grammar; prevent an unclosed facet accumulating the entire file.
                if facet_text.len() + line.len() > 4096 {
                    return Err(Error::Limit("ASCII STL facet bytes"));
                }
                facet_text.push_str(line);
                facet_text.push(' ');
                if kind == "endfacet" {
                    let mut tokens = facet_text.split_whitespace();
                    expect(&mut tokens, "facet")?;
                    expect(&mut tokens, "normal")?;
                    for _ in 0..3 {
                        number(tokens.next())?;
                    }
                    expect(&mut tokens, "outer")?;
                    expect(&mut tokens, "loop")?;
                    let mut triangle = [0; 3];
                    for index in &mut triangle {
                        expect(&mut tokens, "vertex")?;
                        *index = builder.vertex([
                            number(tokens.next())?,
                            number(tokens.next())?,
                            number(tokens.next())?,
                        ])?;
                    }
                    expect(&mut tokens, "endloop")?;
                    expect(&mut tokens, "endfacet")?;
                    if tokens.next().is_some() {
                        return Err(Error::Parse("trailing STL facet data".into()));
                    }
                    builder.triangle(triangle)?;
                    in_facet = false;
                }
            }
            _ => {
                return Err(Error::Parse(format!(
                    "invalid ASCII STL at line {} (or binary count/length mismatch)",
                    line_number + 1
                )))
            }
        }
    }
    if in_solid || in_facet {
        return Err(Error::Parse("truncated ASCII STL".into()));
    }
    Ok(builder.mesh)
}
