var ErrNotFound = errors.New("not found")

func (s *Store) Find(id int64) (*User, error) {
	user, ok := s.users[id]
	if !ok {
		return nil, fmt.Errorf("user %d: %w", id, ErrNotFound)
	}
	return &user, nil
}
