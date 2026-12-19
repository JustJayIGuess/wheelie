import streamlit as st
from wheelie_serde import serialize, deserialize
from wheelie_serde.types.data_entry import DataEntry, DataEntry_StartRecording, DataEntry_ImuFrame, DataEntry_EndRecording
from wheelie_serde.types.imu_frame import ImuFrame
import pandas as pd
from dataclasses import asdict

DEVICE_PATH = "/dev/rdisk4"
BLOCK_SIZE = 512

def read_sectors(device_path: str, start_sector: int, num_sectors: int) -> bytes:
    with open(device_path, "rb", buffering=0) as disk:
        # Seek offset must be a multiple of SECTOR_SIZE (512 bytes)
        disk.seek(start_sector * BLOCK_SIZE)
        return disk.read(num_sectors * BLOCK_SIZE)
    
@st.cache_data
def read_recordings(num_sectors=500, from_cache: str | None = None):
    if from_cache is None:
        raw_data = read_sectors(DEVICE_PATH, start_sector=0, num_sectors=num_sectors)
    else:
        with open(from_cache, "rb") as file:
            raw_data = file.read()

    recordings: list[list[ImuFrame]] = []
    _recording: list[ImuFrame] = []
    remaining = raw_data
    while True:
        if len(remaining) == 0:
            break
        try:
            entry, remaining = deserialize(DataEntry, remaining)  # type: ignore
        except TypeError:
            del _recording
            break

        match entry:
            case DataEntry_StartRecording():
                _recording = []

            case DataEntry_ImuFrame(frame):
                _recording.append(frame[0])

            case DataEntry_EndRecording():
                recordings.append(_recording.copy())

    return [pd.DataFrame([asdict(d) for d in rec]) for rec in recordings]