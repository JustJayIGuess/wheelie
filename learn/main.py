import streamlit as st
import plotly.graph_objects as go
from read_sd import read_recordings
import pandas as pd

# st.markdown(
#     """
#     <style>
#     .js-plotly-plot .selectionlayer,
#     .js-plotly-plot .outline-controllers {
#         pointer-events: none !important;
#     }
#     </style>
#     """,
#     unsafe_allow_html=True,
# )

if "t_range" not in st.session_state:
    st.session_state["t_range"] = None


# @st.cache_data
def plot_3d_column(t, data):
    data_x = [d[0] for d in data]
    data_y = [d[1] for d in data]
    data_z = [d[2] for d in data]

    fig = go.Figure()
    fig.add_trace(go.Scatter(x=t, y=data_x, name="x"))
    fig.add_trace(go.Scatter(x=t, y=data_y, name="y"))
    fig.add_trace(go.Scatter(x=t, y=data_z, name="z"))

    fig.update_layout(
        dragmode="select",
        selectdirection="h",
        # newselection=dict(line=dict(color="rgba(0,0,0,0)", width=2)),
        # activeselection=dict(fillcolor="rgba(0,0,0,0)"),
    )

    if (range := st.session_state["t_range"]) is not None:
        fig.add_vrect(
            range[0],
            range[1],
            fillcolor="rgba(100,100,100,0.5)",
            line_color="rgba(0,0,0,0)",
        )

    event = st.plotly_chart(fig, selection_mode="box", on_select="rerun")

    if event and event["selection"] and event["selection"]["box"]:
        box = event["selection"]["box"][0]
        st.session_state["t_range"] = sorted(box["x"])
        st.rerun()


# @st.cache_data
def plot_1d_column(t, data):
    fig = go.Figure()
    fig.add_trace(go.Scatter(x=t, y=data))
    st.plotly_chart(fig)


if st.button("Load from SD"):
    st.session_state["recordings"] = read_recordings()
    st.session_state.pop("recording_idx", None)
    st.session_state.pop("recording_col", None)


if "recordings" not in st.session_state:
    st.info("No recordings loaded.")
    st.stop()

recordings: list[pd.DataFrame] = st.session_state["recordings"]
rec_idx = st.selectbox("Select recording", options=range(len(recordings)))

if rec_idx is not None:
    recording = recordings[rec_idx]
    st.dataframe(recording.head())
    selectable_cols = [c for c in recording.columns if c != "timestamp"]
    col = st.selectbox("Select column", options=selectable_cols)
    if col is not None:
        t = recording["timestamp"] / 1e6
        if col in ["acc", "gyro", "game_rotation", "gravity"]:
            plot_3d_column(t, recording[col])
        else:
            plot_1d_column(t, recording[col])
