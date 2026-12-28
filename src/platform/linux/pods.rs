use pipewire::spa::pod::serialize::PodSerializer;
use pipewire::spa::pod::{CanonicalFixedSizedPod, Object, Pod, Property, PropertyFlags, Value};
use pipewire::spa::utils::{Choice, ChoiceEnum, ChoiceFlags, Id};
use std::io::Cursor;

pub struct OwnedPod(Vec<u8>);

impl OwnedPod {
    pub fn object(type_: u32, id: u32, properties: Vec<Property>) -> Self {
        let object = Value::Object(Object {
            type_,
            id,
            properties,
        });
        let (bytes, _) = PodSerializer::serialize(Cursor::new(vec![]), &object)
            .expect("writing to memory cannot fail");
        OwnedPod(bytes.into_inner())
    }

    pub fn as_pod(&self) -> &Pod {
        Pod::from_bytes(&self.0).expect("a serialized pod is valid")
    }
}

pub fn property(key: u32, value: Value) -> Property {
    Property {
        key,
        flags: PropertyFlags::empty(),
        value,
    }
}

pub fn id(value: u32) -> Value {
    Value::Id(Id(value))
}

pub fn choice<T: CanonicalFixedSizedPod>(options: ChoiceEnum<T>) -> Choice<T> {
    Choice(ChoiceFlags::empty(), options)
}
