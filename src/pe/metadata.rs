//! CLR metadata parsing helpers.

use crate::pe::io::{read_u16, read_u32, read_u8};
use crate::pe::{PeFile, PeParseError};

const METADATA_SIGNATURE: u32 = 0x424A_5342;
const TABLE_COUNT: usize = 0x2D;
const TABLE_ASSEMBLY_REF: usize = 0x23;
const HEAP_SIZE_STRING: u8 = 0x01;
const HEAP_SIZE_GUID: u8 = 0x02;
const HEAP_SIZE_BLOB: u8 = 0x04;

#[derive(Debug, Clone)]
pub struct ClrMetadataRoot {
    pub signature: u32,
    pub major_version: u16,
    pub minor_version: u16,
    pub version: String,
    pub flags: u16,
}

#[derive(Debug, Clone)]
pub struct ClrMetadataStream {
    pub name: String,
    pub offset: u32,
    pub size: u32,
}

#[derive(Debug, Clone)]
pub struct ClrMethodDef {
    pub token: u32,
    pub rva: u32,
    pub impl_flags: u16,
    pub flags: u16,
    pub name_index: u32,
    pub name: String,
    pub signature: Vec<u8>,
    pub param_list: u32,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct ClrMethodBody {
    pub max_stack: u16,
    pub code: Vec<u8>,
    pub local_var_sig_token: u32,
    pub init_locals: bool,
}

#[derive(Debug, Clone)]
pub struct ClrTypeRef {
    pub scope: u32,
    pub name: String,
    pub namespace: String,
}

#[derive(Debug, Clone)]
pub struct ClrMemberRef {
    pub token: u32,
    pub class: u32,
    pub name: String,
    pub signature: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct ClrTables {
    pub stream_name: String,
    pub heap_sizes: u8,
    pub valid: u64,
    pub sorted: u64,
    pub row_counts: Vec<u32>,
    pub data_offset: usize,
}

#[derive(Debug, Clone)]
pub struct ClrMetadata {
    pub root_offset: usize,
    pub root: ClrMetadataRoot,
    pub streams: Vec<ClrMetadataStream>,
    pub tables: Option<ClrTables>,
}

#[derive(Debug, Clone)]
pub struct ClrAssemblyRef {
    pub name: String,
    pub culture: String,
    pub major: u16,
    pub minor: u16,
    pub build: u16,
    pub revision: u16,
    pub flags: u32,
    pub public_key_or_token: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct ClrManifestResource {
    pub name: String,
    pub offset: u32,
    pub flags: u32,
    pub implementation: u32,
}

impl PeFile {
    pub fn clr_metadata(&self, image: &[u8]) -> Result<Option<ClrMetadata>, PeParseError> {
        let clr = match &self.directories.clr {
            Some(dir) => dir,
            None => return Ok(None),
        };
        let meta_offset = self
            .rva_to_offset(clr.metadata.rva)
            .ok_or(PeParseError::Invalid("clr metadata rva"))? as usize;
        let metadata = parse_metadata_root(image, meta_offset)?;
        Ok(Some(metadata))
    }
}

impl ClrMetadata {
    pub fn stream(&self, name: &str) -> Option<&ClrMetadataStream> {
        self.streams
            .iter()
            .find(|stream| stream.name.eq_ignore_ascii_case(name))
    }

    pub fn stream_bytes<'a>(&self, image: &'a [u8], name: &str) -> Option<&'a [u8]> {
        let stream = self.stream(name)?;
        let start = self.root_offset + stream.offset as usize;
        let end = start + stream.size as usize;
        if end > image.len() {
            return None;
        }
        Some(&image[start..end])
    }

    pub fn assembly_refs(&self, image: &[u8]) -> Result<Vec<ClrAssemblyRef>, PeParseError> {
        let tables = match &self.tables {
            Some(tables) => tables,
            None => return Ok(Vec::new()),
        };
        let rows = tables.row_counts.get(TABLE_ASSEMBLY_REF).copied().unwrap_or(0);
        if rows == 0 {
            return Ok(Vec::new());
        }
        let strings = self
            .stream_bytes(image, "#Strings")
            .ok_or(PeParseError::Invalid("missing #Strings"))?;
        let blob = self
            .stream_bytes(image, "#Blob")
            .ok_or(PeParseError::Invalid("missing #Blob"))?;
        let mut offset = tables.data_offset;
        for table_id in 0..TABLE_ASSEMBLY_REF {
            let count = tables.row_counts.get(table_id).copied().unwrap_or(0);
            if count == 0 {
                continue;
            }
            let row_size = table_row_size(table_id, tables.heap_sizes, &tables.row_counts)?;
            let size = row_size
                .checked_mul(count as usize)
                .ok_or(PeParseError::Invalid("table size overflow"))?;
            offset = offset
                .checked_add(size)
                .ok_or(PeParseError::Invalid("table offset overflow"))?;
        }
        let row_size =
            table_row_size(TABLE_ASSEMBLY_REF, tables.heap_sizes, &tables.row_counts)?;
        let string_index_size = heap_index_size(tables.heap_sizes, HEAP_SIZE_STRING);
        let blob_index_size = heap_index_size(tables.heap_sizes, HEAP_SIZE_BLOB);
        let mut refs = Vec::with_capacity(rows as usize);
        for row in 0..rows {
            let row_offset = offset + row as usize * row_size;
            if row_offset + row_size > image.len() {
                return Err(PeParseError::UnexpectedEof("assemblyref row"));
            }
            let mut cursor = row_offset;
            let major = read_u16(image, cursor)?;
            let minor = read_u16(image, cursor + 2)?;
            let build = read_u16(image, cursor + 4)?;
            let revision = read_u16(image, cursor + 6)?;
            cursor += 8;
            let flags = read_u32(image, cursor)?;
            cursor += 4;
            let public_key_index = read_index(image, cursor, blob_index_size)?;
            cursor += blob_index_size;
            let name_index = read_index(image, cursor, string_index_size)?;
            cursor += string_index_size;
            let culture_index = read_index(image, cursor, string_index_size)?;
            cursor += string_index_size;
            let _hash_index = read_index(image, cursor, blob_index_size)?;
            let name = read_string_from_heap(strings, name_index)?;
            let culture = read_string_from_heap(strings, culture_index)?;
            let public_key_or_token = read_blob_from_heap(blob, public_key_index)?;
            refs.push(ClrAssemblyRef {
                name,
                culture,
                major,
                minor,
                build,
                revision,
                flags,
                public_key_or_token,
            });
        }
        Ok(refs)
    }

    pub fn method_def_by_token(
        &self,
        image: &[u8],
        token: u32,
    ) -> Result<ClrMethodDef, PeParseError> {
        let table = (token >> 24) as usize;
        if table != 0x06 {
            return Err(PeParseError::Invalid("entrypoint token is not MethodDef"));
        }
        let rid = (token & 0x00FF_FFFF) as usize;
        if rid == 0 {
            return Err(PeParseError::Invalid("entrypoint token has zero RID"));
        }
        self.method_def(image, rid)
    }

    pub fn method_def(
        &self,
        image: &[u8],
        rid: usize,
    ) -> Result<ClrMethodDef, PeParseError> {
        let tables = self
            .tables
            .as_ref()
            .ok_or(PeParseError::Invalid("missing #~ tables"))?;
        let rows = tables.row_counts.get(0x06).copied().unwrap_or(0);
        if rid == 0 || rid as u32 > rows {
            return Err(PeParseError::Invalid("method RID out of range"));
        }
        let offset = tables.table_offset(0x06)?;
        let row_size = table_row_size(0x06, tables.heap_sizes, &tables.row_counts)?;
        let row_offset = offset + (rid - 1) * row_size;
        if row_offset + row_size > image.len() {
            return Err(PeParseError::UnexpectedEof("methoddef row"));
        }
        let string_index_size = heap_index_size(tables.heap_sizes, HEAP_SIZE_STRING);
        let blob_index_size = heap_index_size(tables.heap_sizes, HEAP_SIZE_BLOB);
        let mut cursor = row_offset;
        let rva = read_u32(image, cursor)?;
        cursor += 4;
        let impl_flags = read_u16(image, cursor)?;
        let flags = read_u16(image, cursor + 2)?;
        cursor += 4;
        let name_index = read_index(image, cursor, string_index_size)?;
        cursor += string_index_size;
        let sig_index = read_index(image, cursor, blob_index_size)?;
        cursor += blob_index_size;
        let param_list = read_index(image, cursor, table_index_size(&tables.row_counts, 0x08))?;
        let strings = self
            .stream_bytes(image, "#Strings")
            .ok_or(PeParseError::Invalid("missing #Strings"))?;
        let blob = self
            .stream_bytes(image, "#Blob")
            .ok_or(PeParseError::Invalid("missing #Blob"))?;
        let name = read_string_from_heap(strings, name_index)?;
        let signature = read_blob_from_heap(blob, sig_index)?;
        Ok(ClrMethodDef {
            token: 0x0600_0000 | (rid as u32),
            rva,
            impl_flags,
            flags,
            name_index,
            name,
            signature,
            param_list,
        })
    }

    pub fn user_string(&self, image: &[u8], token: u32) -> Result<String, PeParseError> {
        if (token >> 24) != 0x70 {
            return Err(PeParseError::Invalid("token is not UserString"));
        }
        let index = (token & 0x00FF_FFFF) as usize;
        let heap = self
            .stream_bytes(image, "#US")
            .ok_or(PeParseError::Invalid("missing #US heap"))?;
        if index == 0 || index >= heap.len() {
            return Ok(String::new());
        }
        let (len, header) = read_compressed_u32(heap, index)?;
        let start = index + header;
        let end = start + len as usize;
        if end > heap.len() {
            return Err(PeParseError::UnexpectedEof("user string"));
        }
        if len < 2 {
            return Ok(String::new());
        }
        let data = &heap[start..end];
        let byte_len = data.len().saturating_sub(1);
        let mut units = Vec::with_capacity(byte_len / 2);
        for i in (0..byte_len).step_by(2) {
            if i + 1 >= byte_len {
                break;
            }
            units.push(u16::from_le_bytes([data[i], data[i + 1]]));
        }
        Ok(String::from_utf16_lossy(&units))
    }

    pub fn type_ref_by_index(
        &self,
        image: &[u8],
        rid: usize,
    ) -> Result<ClrTypeRef, PeParseError> {
        let tables = self
            .tables
            .as_ref()
            .ok_or(PeParseError::Invalid("missing #~ tables"))?;
        let rows = tables.row_counts.get(0x01).copied().unwrap_or(0);
        if rid == 0 || rid as u32 > rows {
            return Err(PeParseError::Invalid("typeref RID out of range"));
        }
        let offset = tables.table_offset(0x01)?;
        let row_size = table_row_size(0x01, tables.heap_sizes, &tables.row_counts)?;
        let row_offset = offset + (rid - 1) * row_size;
        if row_offset + row_size > image.len() {
            return Err(PeParseError::UnexpectedEof("typeref row"));
        }
        let string_index_size = heap_index_size(tables.heap_sizes, HEAP_SIZE_STRING);
        let mut cursor = row_offset;
        let scope = read_index(
            image,
            cursor,
            coded_index_size(CodedIndex::ResolutionScope, &tables.row_counts),
        )?;
        cursor += coded_index_size(CodedIndex::ResolutionScope, &tables.row_counts);
        let name_index = read_index(image, cursor, string_index_size)?;
        cursor += string_index_size;
        let namespace_index = read_index(image, cursor, string_index_size)?;
        let strings = self
            .stream_bytes(image, "#Strings")
            .ok_or(PeParseError::Invalid("missing #Strings"))?;
        let name = read_string_from_heap(strings, name_index)?;
        let namespace = read_string_from_heap(strings, namespace_index)?;
        Ok(ClrTypeRef {
            scope,
            name,
            namespace,
        })
    }

    pub fn member_ref_by_token(
        &self,
        image: &[u8],
        token: u32,
    ) -> Result<ClrMemberRef, PeParseError> {
        let table = (token >> 24) as usize;
        if table != 0x0A {
            return Err(PeParseError::Invalid("token is not MemberRef"));
        }
        let rid = (token & 0x00FF_FFFF) as usize;
        if rid == 0 {
            return Err(PeParseError::Invalid("memberref RID is zero"));
        }
        self.member_ref(image, rid)
    }

    pub fn member_ref(
        &self,
        image: &[u8],
        rid: usize,
    ) -> Result<ClrMemberRef, PeParseError> {
        let tables = self
            .tables
            .as_ref()
            .ok_or(PeParseError::Invalid("missing #~ tables"))?;
        let rows = tables.row_counts.get(0x0A).copied().unwrap_or(0);
        if rid == 0 || rid as u32 > rows {
            return Err(PeParseError::Invalid("memberref RID out of range"));
        }
        let offset = tables.table_offset(0x0A)?;
        let row_size = table_row_size(0x0A, tables.heap_sizes, &tables.row_counts)?;
        let row_offset = offset + (rid - 1) * row_size;
        if row_offset + row_size > image.len() {
            return Err(PeParseError::UnexpectedEof("memberref row"));
        }
        let string_index_size = heap_index_size(tables.heap_sizes, HEAP_SIZE_STRING);
        let blob_index_size = heap_index_size(tables.heap_sizes, HEAP_SIZE_BLOB);
        let mut cursor = row_offset;
        let class = read_index(
            image,
            cursor,
            coded_index_size(CodedIndex::MemberRefParent, &tables.row_counts),
        )?;
        cursor += coded_index_size(CodedIndex::MemberRefParent, &tables.row_counts);
        let name_index = read_index(image, cursor, string_index_size)?;
        cursor += string_index_size;
        let sig_index = read_index(image, cursor, blob_index_size)?;
        let strings = self
            .stream_bytes(image, "#Strings")
            .ok_or(PeParseError::Invalid("missing #Strings"))?;
        let blob = self
            .stream_bytes(image, "#Blob")
            .ok_or(PeParseError::Invalid("missing #Blob"))?;
        let name = read_string_from_heap(strings, name_index)?;
        let signature = read_blob_from_heap(blob, sig_index)?;
        Ok(ClrMemberRef {
            token: 0x0A00_0000 | (rid as u32),
            class,
            name,
            signature,
        })
    }

    pub fn manifest_resources(
        &self,
        image: &[u8],
    ) -> Result<Vec<ClrManifestResource>, PeParseError> {
        let tables = match &self.tables {
            Some(tables) => tables,
            None => return Ok(Vec::new()),
        };
        let rows = tables.row_counts.get(0x28).copied().unwrap_or(0);
        if rows == 0 {
            return Ok(Vec::new());
        }
        let offset = tables.table_offset(0x28)?;
        let row_size = table_row_size(0x28, tables.heap_sizes, &tables.row_counts)?;
        let string_index_size = heap_index_size(tables.heap_sizes, HEAP_SIZE_STRING);
        let impl_index_size = coded_index_size(CodedIndex::Implementation, &tables.row_counts);
        let strings = self
            .stream_bytes(image, "#Strings")
            .ok_or(PeParseError::Invalid("missing #Strings"))?;
        let mut resources = Vec::with_capacity(rows as usize);
        for row in 0..rows {
            let row_offset = offset + row as usize * row_size;
            if row_offset + row_size > image.len() {
                return Err(PeParseError::UnexpectedEof("manifestresource row"));
            }
            let mut cursor = row_offset;
            let data_offset = read_u32(image, cursor)?;
            cursor += 4;
            let flags = read_u32(image, cursor)?;
            cursor += 4;
            let name_index = read_index(image, cursor, string_index_size)?;
            cursor += string_index_size;
            let implementation = read_index(image, cursor, impl_index_size)?;
            let name = read_string_from_heap(strings, name_index)?;
            resources.push(ClrManifestResource {
                name,
                offset: data_offset,
                flags,
                implementation,
            });
        }
        Ok(resources)
    }

    pub fn manifest_resource_bytes(
        &self,
        pe: &PeFile,
        image: &[u8],
        name: &str,
    ) -> Result<Option<Vec<u8>>, PeParseError> {
        let clr = match &pe.directories.clr {
            Some(dir) => dir,
            None => return Ok(None),
        };
        if clr.resources.rva == 0 || clr.resources.size == 0 {
            return Ok(None);
        }
        let resources = self.manifest_resources(image)?;
        let entry = resources.iter().find(|entry| entry.name == name);
        let Some(entry) = entry else {
            return Ok(None);
        };
        if entry.implementation != 0 {
            return Ok(None);
        }
        let base = pe
            .rva_to_offset(clr.resources.rva)
            .ok_or(PeParseError::Invalid("clr resources rva"))? as usize;
        let start = base
            .checked_add(entry.offset as usize)
            .ok_or(PeParseError::Invalid("clr resource offset overflow"))?;
        if start + 4 > image.len() {
            return Err(PeParseError::UnexpectedEof("manifest resource size"));
        }
        let size = read_u32(image, start)? as usize;
        let data_start = start + 4;
        let data_end = data_start + size;
        if data_end > image.len() {
            return Err(PeParseError::UnexpectedEof("manifest resource data"));
        }
        Ok(Some(image[data_start..data_end].to_vec()))
    }
}

fn parse_metadata_root(image: &[u8], offset: usize) -> Result<ClrMetadata, PeParseError> {
    if offset + 16 > image.len() {
        return Err(PeParseError::UnexpectedEof("metadata header"));
    }
    let signature = read_u32(image, offset)?;
    if signature != METADATA_SIGNATURE {
        return Err(PeParseError::InvalidSignature("clr metadata"));
    }
    let major_version = read_u16(image, offset + 4)?;
    let minor_version = read_u16(image, offset + 6)?;
    let _reserved = read_u32(image, offset + 8)?;
    let version_len = read_u32(image, offset + 12)? as usize;
    let version_start = offset + 16;
    let version_end = version_start + version_len;
    if version_end > image.len() {
        return Err(PeParseError::UnexpectedEof("metadata version"));
    }
    let mut version = String::from_utf8_lossy(&image[version_start..version_end]).to_string();
    version = version.trim_end_matches('\0').to_string();
    let mut cursor = align4(version_end);
    if cursor + 4 > image.len() {
        return Err(PeParseError::UnexpectedEof("metadata flags"));
    }
    let flags = read_u16(image, cursor)?;
    let stream_count = read_u16(image, cursor + 2)? as usize;
    cursor += 4;
    let mut streams = Vec::with_capacity(stream_count);
    for _ in 0..stream_count {
        if cursor + 8 > image.len() {
            return Err(PeParseError::UnexpectedEof("metadata stream header"));
        }
        let stream_offset = read_u32(image, cursor)?;
        let stream_size = read_u32(image, cursor + 4)?;
        cursor += 8;
        let name_start = cursor;
        let mut name_end = cursor;
        while name_end < image.len() && image[name_end] != 0 {
            name_end += 1;
        }
        if name_end >= image.len() {
            return Err(PeParseError::UnexpectedEof("metadata stream name"));
        }
        let name = String::from_utf8_lossy(&image[name_start..name_end]).to_string();
        cursor = align4(name_end + 1);
        streams.push(ClrMetadataStream {
            name,
            offset: stream_offset,
            size: stream_size,
        });
    }
    let root = ClrMetadataRoot {
        signature,
        major_version,
        minor_version,
        version,
        flags,
    };
    let tables = parse_tables_stream(image, offset, &streams)?;
    Ok(ClrMetadata {
        root_offset: offset,
        root,
        streams,
        tables,
    })
}

fn parse_tables_stream(
    image: &[u8],
    root_offset: usize,
    streams: &[ClrMetadataStream],
) -> Result<Option<ClrTables>, PeParseError> {
    let stream = streams
        .iter()
        .find(|stream| stream.name == "#~" || stream.name == "#-");
    let Some(stream) = stream else {
        return Ok(None);
    };
    let offset = root_offset + stream.offset as usize;
    if offset + 24 > image.len() {
        return Err(PeParseError::UnexpectedEof("tables header"));
    }
    let _reserved = read_u32(image, offset)?;
    let _major = read_u8(image, offset + 4)?;
    let _minor = read_u8(image, offset + 5)?;
    let heap_sizes = read_u8(image, offset + 6)?;
    let _reserved2 = read_u8(image, offset + 7)?;
    let valid = read_u64(image, offset + 8)?;
    let sorted = read_u64(image, offset + 16)?;
    let mut cursor = offset + 24;
    let mut row_counts = vec![0u32; TABLE_COUNT];
    for table_id in 0..TABLE_COUNT {
        if (valid >> table_id) & 1 == 0 {
            continue;
        }
        let value = read_u32(image, cursor)?;
        cursor += 4;
        row_counts[table_id] = value;
    }
    Ok(Some(ClrTables {
        stream_name: stream.name.clone(),
        heap_sizes,
        valid,
        sorted,
        row_counts,
        data_offset: cursor,
    }))
}

fn align4(value: usize) -> usize {
    (value + 3) & !3
}

fn heap_index_size(heap_sizes: u8, mask: u8) -> usize {
    if heap_sizes & mask != 0 {
        4
    } else {
        2
    }
}

fn table_index_size(row_counts: &[u32], table: usize) -> usize {
    let rows = row_counts.get(table).copied().unwrap_or(0);
    if rows < 0x1_0000 {
        2
    } else {
        4
    }
}

impl ClrTables {
    fn table_offset(&self, table_id: usize) -> Result<usize, PeParseError> {
        let mut offset = self.data_offset;
        for id in 0..table_id {
            let count = self.row_counts.get(id).copied().unwrap_or(0);
            if count == 0 {
                continue;
            }
            let row_size = table_row_size(id, self.heap_sizes, &self.row_counts)?;
            let size = row_size
                .checked_mul(count as usize)
                .ok_or(PeParseError::Invalid("table size overflow"))?;
            offset = offset
                .checked_add(size)
                .ok_or(PeParseError::Invalid("table offset overflow"))?;
        }
        Ok(offset)
    }
}

impl ClrMethodBody {
    pub fn parse(pe: &PeFile, image: &[u8], rva: u32) -> Result<Self, PeParseError> {
        if rva == 0 {
            return Err(PeParseError::Invalid("method RVA is zero"));
        }
        let offset = pe
            .rva_to_offset(rva)
            .ok_or(PeParseError::Invalid("method RVA out of range"))? as usize;
        if offset >= image.len() {
            return Err(PeParseError::UnexpectedEof("method header"));
        }
        let first = read_u8(image, offset)?;
        let format = first & 0x3;
        if format == 0x2 {
            let code_size = (first >> 2) as usize;
            let code_start = offset + 1;
            let code_end = code_start + code_size;
            if code_end > image.len() {
                return Err(PeParseError::UnexpectedEof("method body"));
            }
            return Ok(ClrMethodBody {
                max_stack: 8,
                code: image[code_start..code_end].to_vec(),
                local_var_sig_token: 0,
                init_locals: false,
            });
        }
        if format != 0x3 {
            return Err(PeParseError::Invalid("unknown method header format"));
        }
        if offset + 12 > image.len() {
            return Err(PeParseError::UnexpectedEof("fat method header"));
        }
        let flags = read_u16(image, offset)?;
        let header_size = ((flags >> 12) & 0xF) as usize * 4;
        let max_stack = read_u16(image, offset + 2)?;
        let code_size = read_u32(image, offset + 4)? as usize;
        let local_var_sig_token = read_u32(image, offset + 8)?;
        let code_start = offset + header_size;
        let code_end = code_start + code_size;
        if code_end > image.len() {
            return Err(PeParseError::UnexpectedEof("fat method body"));
        }
        let init_locals = flags & 0x10 != 0;
        Ok(ClrMethodBody {
            max_stack,
            code: image[code_start..code_end].to_vec(),
            local_var_sig_token,
            init_locals,
        })
    }
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
enum CodedIndex {
    TypeDefOrRef,
    HasConstant,
    HasCustomAttribute,
    HasFieldMarshal,
    HasDeclSecurity,
    MemberRefParent,
    HasSemantics,
    MethodDefOrRef,
    MemberForwarded,
    Implementation,
    CustomAttributeType,
    ResolutionScope,
    TypeOrMethodDef,
}

fn coded_index_size(kind: CodedIndex, row_counts: &[u32]) -> usize {
    let (tag_bits, tables): (u32, &[usize]) = match kind {
        CodedIndex::TypeDefOrRef => (2, &[0x02, 0x01, 0x1B]),
        CodedIndex::HasConstant => (2, &[0x04, 0x08, 0x17]),
        CodedIndex::HasCustomAttribute => (
            5,
            &[
                0x06, 0x04, 0x01, 0x02, 0x08, 0x09, 0x0A, 0x00, 0x0E, 0x17, 0x14, 0x11, 0x1A,
                0x1B, 0x20, 0x23, 0x26, 0x27, 0x28, 0x2A, 0x2C, 0x2B,
            ],
        ),
        CodedIndex::HasFieldMarshal => (1, &[0x04, 0x08]),
        CodedIndex::HasDeclSecurity => (2, &[0x02, 0x06, 0x20]),
        CodedIndex::MemberRefParent => (3, &[0x02, 0x01, 0x1A, 0x06, 0x1B]),
        CodedIndex::HasSemantics => (1, &[0x14, 0x17]),
        CodedIndex::MethodDefOrRef => (1, &[0x06, 0x0A]),
        CodedIndex::MemberForwarded => (1, &[0x04, 0x06]),
        CodedIndex::Implementation => (2, &[0x26, 0x23, 0x27]),
        CodedIndex::CustomAttributeType => (3, &[0x06, 0x0A]),
        CodedIndex::ResolutionScope => (2, &[0x00, 0x1A, 0x23, 0x01]),
        CodedIndex::TypeOrMethodDef => (1, &[0x02, 0x06]),
    };
    let max_rows = tables
        .iter()
        .map(|&table| row_counts.get(table).copied().unwrap_or(0))
        .max()
        .unwrap_or(0);
    let limit = 1u32 << (16 - tag_bits);
    if max_rows < limit {
        2
    } else {
        4
    }
}

fn table_row_size(
    table: usize,
    heap_sizes: u8,
    row_counts: &[u32],
) -> Result<usize, PeParseError> {
    let string_index = heap_index_size(heap_sizes, HEAP_SIZE_STRING);
    let guid_index = heap_index_size(heap_sizes, HEAP_SIZE_GUID);
    let blob_index = heap_index_size(heap_sizes, HEAP_SIZE_BLOB);
    let size = match table {
        0x00 => 2 + string_index + guid_index * 3,
        0x01 => coded_index_size(CodedIndex::ResolutionScope, row_counts) + string_index * 2,
        0x02 => {
            4 + string_index * 2 + coded_index_size(CodedIndex::TypeDefOrRef, row_counts)
                + table_index_size(row_counts, 0x04)
                + table_index_size(row_counts, 0x06)
        }
        0x03 => table_index_size(row_counts, 0x04),
        0x04 => 2 + string_index + blob_index,
        0x05 => table_index_size(row_counts, 0x06),
        0x06 => 4 + 2 + 2 + string_index + blob_index + table_index_size(row_counts, 0x08),
        0x07 => table_index_size(row_counts, 0x08),
        0x08 => 2 + 2 + string_index,
        0x09 => table_index_size(row_counts, 0x02)
            + coded_index_size(CodedIndex::TypeDefOrRef, row_counts),
        0x0A => coded_index_size(CodedIndex::MemberRefParent, row_counts)
            + string_index
            + blob_index,
        0x0B => 1 + 1 + coded_index_size(CodedIndex::HasConstant, row_counts) + blob_index,
        0x0C => coded_index_size(CodedIndex::HasCustomAttribute, row_counts)
            + coded_index_size(CodedIndex::CustomAttributeType, row_counts)
            + blob_index,
        0x0D => coded_index_size(CodedIndex::HasFieldMarshal, row_counts) + blob_index,
        0x0E => 2 + coded_index_size(CodedIndex::HasDeclSecurity, row_counts) + blob_index,
        0x0F => 2 + 4 + table_index_size(row_counts, 0x02),
        0x10 => 4 + table_index_size(row_counts, 0x04),
        0x11 => blob_index,
        0x12 => table_index_size(row_counts, 0x02) + table_index_size(row_counts, 0x14),
        0x13 => table_index_size(row_counts, 0x14),
        0x14 => 2 + string_index + coded_index_size(CodedIndex::TypeDefOrRef, row_counts),
        0x15 => table_index_size(row_counts, 0x02) + table_index_size(row_counts, 0x17),
        0x16 => table_index_size(row_counts, 0x17),
        0x17 => 2 + string_index + blob_index,
        0x18 => 2 + table_index_size(row_counts, 0x06)
            + coded_index_size(CodedIndex::HasSemantics, row_counts),
        0x19 => table_index_size(row_counts, 0x02)
            + coded_index_size(CodedIndex::MethodDefOrRef, row_counts) * 2,
        0x1A => string_index,
        0x1B => blob_index,
        0x1C => 2 + coded_index_size(CodedIndex::MemberForwarded, row_counts) + string_index
            + table_index_size(row_counts, 0x1A),
        0x1D => 4 + table_index_size(row_counts, 0x04),
        0x1E => 4 + 4,
        0x1F => 4,
        0x20 => 4 + 2 + 2 + 2 + 2 + 4 + blob_index + string_index * 2,
        0x21 => 4,
        0x22 => 4 + 4 + 4,
        0x23 => 2 + 2 + 2 + 2 + 4 + blob_index + string_index * 2 + blob_index,
        0x24 => 4 + table_index_size(row_counts, 0x23),
        0x25 => 4 + 4 + 4 + table_index_size(row_counts, 0x23),
        0x26 => 4 + string_index + blob_index,
        0x27 => 4 + 4 + string_index * 2 + coded_index_size(CodedIndex::Implementation, row_counts),
        0x28 => 4 + 4 + string_index + coded_index_size(CodedIndex::Implementation, row_counts),
        0x29 => table_index_size(row_counts, 0x02) * 2,
        0x2A => 2 + 2 + coded_index_size(CodedIndex::TypeOrMethodDef, row_counts) + string_index,
        0x2B => coded_index_size(CodedIndex::MethodDefOrRef, row_counts) + blob_index,
        0x2C => table_index_size(row_counts, 0x2A)
            + coded_index_size(CodedIndex::TypeDefOrRef, row_counts),
        _ => return Err(PeParseError::Invalid("unsupported metadata table")),
    };
    Ok(size)
}

fn read_index(data: &[u8], offset: usize, size: usize) -> Result<u32, PeParseError> {
    match size {
        2 => Ok(read_u16(data, offset)? as u32),
        4 => Ok(read_u32(data, offset)?),
        _ => Err(PeParseError::Invalid("invalid index size")),
    }
}

fn read_u64(data: &[u8], offset: usize) -> Result<u64, PeParseError> {
    if offset + 8 > data.len() {
        return Err(PeParseError::UnexpectedEof("u64"));
    }
    Ok(u64::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
        data[offset + 4],
        data[offset + 5],
        data[offset + 6],
        data[offset + 7],
    ]))
}

fn read_string_from_heap(heap: &[u8], index: u32) -> Result<String, PeParseError> {
    if index == 0 {
        return Ok(String::new());
    }
    let start = index as usize;
    if start >= heap.len() {
        return Err(PeParseError::UnexpectedEof("string heap"));
    }
    let mut end = start;
    while end < heap.len() && heap[end] != 0 {
        end += 1;
    }
    Ok(String::from_utf8_lossy(&heap[start..end]).to_string())
}

fn read_blob_from_heap(heap: &[u8], index: u32) -> Result<Vec<u8>, PeParseError> {
    if index == 0 {
        return Ok(Vec::new());
    }
    let start = index as usize;
    if start >= heap.len() {
        return Err(PeParseError::UnexpectedEof("blob heap"));
    }
    let (len, header) = read_compressed_u32(heap, start)?;
    let data_start = start + header;
    let data_end = data_start + len as usize;
    if data_end > heap.len() {
        return Err(PeParseError::UnexpectedEof("blob data"));
    }
    Ok(heap[data_start..data_end].to_vec())
}

pub(crate) fn read_compressed_u32(
    data: &[u8],
    offset: usize,
) -> Result<(u32, usize), PeParseError> {
    if offset >= data.len() {
        return Err(PeParseError::UnexpectedEof("compressed int"));
    }
    let first = data[offset];
    if first & 0x80 == 0 {
        return Ok((first as u32, 1));
    }
    if first & 0xC0 == 0x80 {
        if offset + 1 >= data.len() {
            return Err(PeParseError::UnexpectedEof("compressed int"));
        }
        let value = ((first as u32 & 0x3F) << 8) | data[offset + 1] as u32;
        return Ok((value, 2));
    }
    if first & 0xE0 == 0xC0 {
        if offset + 3 >= data.len() {
            return Err(PeParseError::UnexpectedEof("compressed int"));
        }
        let value = ((first as u32 & 0x1F) << 24)
            | (data[offset + 1] as u32) << 16
            | (data[offset + 2] as u32) << 8
            | (data[offset + 3] as u32);
        return Ok((value, 4));
    }
    Err(PeParseError::Invalid("compressed int"))
}
