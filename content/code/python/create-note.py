@app.post("/notes", status_code=201)
async def create_note(note: NoteIn, db: Session = Depends(get_db)):
    if await db.scalar(select(Note).where(Note.title == note.title)):
        raise HTTPException(409, detail="This title is taken")
    row = Note(**note.model_dump())
    db.add(row)
    await db.commit()
    return {"id": row.id, "title": row.title}
