use super::*;

pub(super) fn parse(bytes: &[u8], units: LengthUnit, limits: ImportLimits) -> Result<Mesh> {
    let text = std::str::from_utf8(bytes).map_err(|_| Error::Parse("OBJ must be UTF-8".into()))?;
    let mut builder = Builder::new(units, limits);
    let mut vertex_indices = Vec::new();
    for (line_number, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        let mut tokens = line.split_whitespace();
        let Some(kind) = tokens.next() else { continue };
        let result = (|| -> Result<()> {
            match kind {
                "v" => {
                    if vertex_indices.len() >= limits.max_vertices {
                        return Err(Error::Limit("OBJ vertex records"));
                    }
                    let point = [
                        number(tokens.next())?,
                        number(tokens.next())?,
                        number(tokens.next())?,
                    ];
                    if let Some(weight) = tokens.next() {
                        if number(Some(weight))? != 1.0 || tokens.next().is_some() {
                            return Err(Error::Parse(
                                "weighted/colored OBJ vertices are unsupported".into(),
                            ));
                        }
                    }
                    vertex_indices.push(builder.vertex(point)?);
                }
                "f" => {
                    let mut triangle = [0; 3];
                    for index in &mut triangle {
                        let token = tokens
                            .next()
                            .ok_or_else(|| Error::Parse("face needs three vertices".into()))?;
                        let raw = token
                            .split('/')
                            .next()
                            .unwrap_or("")
                            .parse::<i64>()
                            .map_err(|_| Error::Parse("invalid OBJ face index".into()))?;
                        let resolved = if raw > 0 {
                            raw - 1
                        } else {
                            (vertex_indices.len() as i64).checked_add(raw).unwrap_or(-1)
                        };
                        if raw == 0 || resolved < 0 || resolved as usize >= vertex_indices.len() {
                            return Err(Error::Parse("OBJ face index out of range".into()));
                        }
                        *index = vertex_indices[resolved as usize];
                    }
                    if tokens.next().is_some() {
                        return Err(Error::Parse(
                            "only triangulated OBJ faces are supported; triangulate during export"
                                .into(),
                        ));
                    }
                    builder.triangle(triangle)?;
                }
                "o" | "g" => builder.object(line[kind.len()..].trim())?,
                // Geometry-only import: no material files are opened or downloaded.
                "vt" | "vn" | "s" | "usemtl" | "mtllib" => {}
                _ => return Err(Error::Parse(format!("unsupported OBJ directive: {kind}"))),
            }
            Ok(())
        })();
        result.map_err(|e| match e {
            Error::Parse(message) => Error::Parse(format!("line {}: {message}", line_number + 1)),
            other => other,
        })?;
    }
    Ok(builder.mesh)
}
